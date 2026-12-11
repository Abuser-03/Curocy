#!/usr/bin/env python3

from __future__ import annotations

import argparse
import json
import logging
import random
import signal
import sys
import threading
from dataclasses import dataclass
from datetime import datetime, timedelta, timezone
from typing import Any
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import Request, urlopen


LOG = logging.getLogger("odds-simulator")

BOOKMAKER_PRESETS = (
    ("Fonbet", "https://www.fonbet.ru", 30),
    ("BetBoom", "https://www.betboom.ru", 30),
    ("Liga Stavok", "https://www.ligastavok.ru", 60),
    ("Winline", "https://www.winline.ru", 45),
    ("BetCity", "https://www.betcity.ru", 45),
)

MARKET_PRESETS = (
    ("1x2", "regular", None, ("1", "X", "2")),
    ("total", "regular", 2.5, ("over", "under")),
    ("btts", "regular", None, ("yes", "no")),
)

BASE_VALUES = {
    "1": 2.10,
    "X": 3.35,
    "2": 3.05,
    "over": 1.92,
    "under": 1.88,
    "yes": 1.86,
    "no": 1.94,
}


@dataclass(frozen=True)
class MarketContext:
    event: dict[str, Any]
    market: dict[str, Any]


class RestApi:
    """Минимальный JSON-клиент для существующего Axum API."""

    def __init__(self, base_url: str, timeout: float = 20.0) -> None:
        self.base_url = base_url.rstrip("/")
        self.timeout = timeout

    def get(self, path: str, **query: Any) -> Any:
        return self._request("GET", path, query=query)

    def post(self, path: str, payload: dict[str, Any]) -> Any:
        return self._request("POST", path, payload=payload)

    def _request(
        self,
        method: str,
        path: str,
        *,
        query: dict[str, Any] | None = None,
        payload: dict[str, Any] | None = None,
    ) -> Any:
        clean_query = {
            key: value
            for key, value in (query or {}).items()
            if value is not None
        }
        url = f"{self.base_url}/{path.lstrip('/')}"
        if clean_query:
            url = f"{url}?{urlencode(clean_query)}"

        body = None
        headers = {"Accept": "application/json"}
        if payload is not None:
            body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
            headers["Content-Type"] = "application/json"

        request = Request(url, data=body, headers=headers, method=method)
        try:
            with urlopen(request, timeout=self.timeout) as response:
                raw = response.read()
        except HTTPError as exc:
            details = exc.read().decode("utf-8", errors="replace")
            raise RuntimeError(
                f"{method} {url}: HTTP {exc.code}: {details}"
            ) from exc
        except URLError as exc:
            raise RuntimeError(f"{method} {url}: {exc.reason}") from exc

        if not raw:
            return None
        try:
            return json.loads(raw.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise RuntimeError(f"{method} {url}: ответ не является JSON") from exc


class OddsSimulator:
    def __init__(
        self,
        api: RestApi,
        *,
        event_count: int,
        max_age_seconds: int,
        seed: int | None,
        unavailable_probability: float,
    ) -> None:
        self.api = api
        self.event_count = event_count
        self.max_age_seconds = max_age_seconds
        self.random = random.Random(seed)
        self.unavailable_probability = unavailable_probability
        self.bookmakers: list[dict[str, Any]] = []
        self.bookmaker_names: dict[str, str] = {}
        self.contexts: list[MarketContext] = []
        self.current_values: dict[tuple[str, str], float] = {}

    def bootstrap(self) -> None:
        """Подготавливает топологию данных, не создавая дубликаты при перезапуске."""
        self.bookmakers = self._ensure_bookmakers()
        self.bookmaker_names = {bookmaker["id"]: bookmaker["name"] for bookmaker in self.bookmakers}
        events = self._ensure_events()
        self.contexts = self._ensure_markets(events)
        self._load_latest_values()

        outcome_count = sum(len(context.market.get("outcomes", [])) for context in self.contexts)
        LOG.info(
            "Подготовлено: %d букмекеров, %d событий, %d рынков, %d исходов",
            len(self.bookmakers),
            len(events),
            len(self.contexts),
            outcome_count,
        )
        LOG.info(
            "За один цикл будет создано до %d новых снимков коэффициентов",
            outcome_count * len(self.bookmakers),
        )

    def _ensure_bookmakers(self) -> list[dict[str, Any]]:
        rows = self.api.get("/bookmakers", limit=500, offset=0)
        by_name = {row["name"].casefold(): row for row in rows}

        for name, site_url, poll_interval in BOOKMAKER_PRESETS:
            if name.casefold() in by_name:
                continue
            LOG.info("Создаётся букмекер: %s", name)
            row = self.api.post(
                "/bookmakers",
                {
                    "name": name,
                    "siteUrl": site_url,
                    "isActive": True,
                    "pollIntervalSec": poll_interval,
                },
            )
            by_name[name.casefold()] = row

        return [by_name[name.casefold()] for name, _, _ in BOOKMAKER_PRESETS]

    def _ensure_events(self) -> list[dict[str, Any]]:
        tournaments = self.api.get("/tournaments", limit=500, offset=0)
        teams = self.api.get("/teams", limit=500, offset=0)
        events = self.api.get(
            "/events",
            limit=500,
            offset=0,
            orderBy="startTime",
            sort="asc",
        )

        teams_by_sport: dict[int, list[dict[str, Any]]] = {}
        for team in teams:
            sport_id = team.get("sportId", team.get("sport_id"))
            teams_by_sport.setdefault(sport_id, []).append(team)

        eligible = []
        for tournament in tournaments:
            sport_id = tournament.get("sportId", tournament.get("sport_id"))
            if len(teams_by_sport.get(sport_id, [])) >= 2:
                eligible.append((tournament, teams_by_sport[sport_id]))

        if not eligible:
            raise RuntimeError(
                "Не найдено ни одного турнира с двумя командами того же вида спорта. "
                "Сначала примените начальные миграции справочников."
            )

        missing = max(0, self.event_count - len(events))
        start_base = datetime.now(timezone.utc).replace(microsecond=0) + timedelta(hours=3)
        for index in range(missing):
            tournament, sport_teams = eligible[index % len(eligible)]
            pair_index = (index // len(eligible)) % (len(sport_teams) // 2)
            home = sport_teams[(pair_index * 2) % len(sport_teams)]
            away = sport_teams[(pair_index * 2 + 1) % len(sport_teams)]
            if home["id"] == away["id"]:
                away = sport_teams[(pair_index * 2 + 2) % len(sport_teams)]

            LOG.info(
                "Создаётся событие: %s — %s (%s)",
                home["name"],
                away["name"],
                tournament["name"],
            )
            events.append(
                self.api.post(
                    "/events",
                    {
                        "tournamentId": tournament["id"],
                        "homeTeamId": home["id"],
                        "awayTeamId": away["id"],
                        "startTime": self._iso(start_base + timedelta(hours=index * 2)),
                        "status": "scheduled",
                    },
                )
            )

        return events[: self.event_count]

    def _ensure_markets(self, events: list[dict[str, Any]]) -> list[MarketContext]:
        contexts: list[MarketContext] = []
        for event in events:
            event_id = event["id"]
            markets = self.api.get(f"/events/{event_id}/markets")
            for market_type, period, line, outcome_codes in MARKET_PRESETS:
                market = next(
                    (
                        row
                        for row in markets
                        if row.get("marketType") == market_type
                        and row.get("period") == period
                        and row.get("line") == line
                    ),
                    None,
                )
                if market is None:
                    LOG.info(
                        "Создаётся рынок %s для события %s — %s",
                        market_type,
                        event.get("homeTeamName", "?"),
                        event.get("awayTeamName", "?"),
                    )
                    market = self.api.post(
                        f"/events/{event_id}/markets",
                        {
                            "marketType": market_type,
                            "period": period,
                            "line": line,
                            "outcomes": list(outcome_codes),
                        },
                    )

                actual_codes = {
                    outcome["code"] for outcome in market.get("outcomes", [])
                }
                missing_codes = set(outcome_codes) - actual_codes
                if missing_codes:
                    raise RuntimeError(
                        f"В рынке {market['id']} отсутствуют исходы: "
                        f"{', '.join(sorted(missing_codes))}"
                    )
                contexts.append(MarketContext(event=event, market=market))
        return contexts

    def _load_latest_values(self) -> None:
        rows = self.api.get("/odds", latestOnly="true", limit=500, offset=0)
        for row in rows:
            outcome_id = row.get("outcomeId", row.get("outcome_id"))
            bookmaker_id = row.get("bookmakerId", row.get("bookmaker_id"))
            if outcome_id and bookmaker_id:
                self.current_values[(outcome_id, bookmaker_id)] = float(row["value"])
        LOG.info("Из БД восстановлено последних значений: %d", len(self.current_values))

    def run_cycle(self) -> None:
        """Отправляет один полный снимок и читает пересчитанные сравнения."""
        collected_at = self._iso(datetime.now(timezone.utc))
        created = 0
        failed = 0

        for context in self.contexts:
            market_type = context.market["marketType"]
            for outcome in context.market.get("outcomes", []):
                outcome_id = outcome["id"]
                for bookmaker in self.bookmakers:
                    bookmaker_id = bookmaker["id"]
                    key = (outcome_id, bookmaker_id)
                    value = self._next_value(key, outcome["code"], market_type)
                    payload = {
                        "outcomeId": outcome_id,
                        "bookmakerId": bookmaker_id,
                        "value": value,
                        "collectedAt": collected_at,
                        "isAvailable": self.random.random() >= self.unavailable_probability,
                    }
                    try:
                        self.api.post("/odds", payload)
                    except RuntimeError as exc:
                        failed += 1
                        LOG.error("Снимок не сохранён: %s", exc)
                        continue
                    self.current_values[key] = value
                    created += 1

        LOG.info(
            "%s: отправлено снимков %d, ошибок %d",
            collected_at,
            created,
            failed,
        )
        if created == 0:
            raise RuntimeError("Ни один снимок не сохранён; сводка не запрашивается")

        self._read_comparisons()

    def _next_value(self, key: tuple[str, str], code: str, market_type: str) -> float:
        previous = self.current_values.get(key)
        if previous is None:
            value = BASE_VALUES.get(code, 2.0) * self.random.uniform(0.94, 1.06)
        else:
            # Небольшой random walk плюс редкие более заметные движения линии.
            change = self.random.gauss(0.0, 0.022)
            if self.random.random() < 0.04:
                change += self.random.gauss(0.0, 0.075)
            value = previous + change

        if market_type in {"total", "btts"}:
            value = max(1.45, value)
        return round(min(25.0, max(1.03, value)), 2)

    def _read_comparisons(self) -> None:
        events: dict[str, dict[str, Any]] = {}
        for context in self.contexts:
            events[context.event["id"]] = context.event

        bookmaker_ids = ",".join(bookmaker["id"] for bookmaker in self.bookmakers)
        for event_id, event in events.items():
            comparison = self.api.get(
                f"/events/{event_id}/comparison",
                bookmakerIds=bookmaker_ids,
                maxAgeSeconds=self.max_age_seconds,
            )
            lines = []
            for market in comparison.get("markets", []):
                best_parts = []
                for outcome in market.get("outcomes", []):
                    best = outcome.get("best")
                    if best is None:
                        best_parts.append(f"{outcome['code']}: нет свежих")
                        continue
                    best_id = best.get("bookmakerId", best.get("bookmaker_id"))
                    name = self.bookmaker_names.get(best_id, str(best_id))
                    best_parts.append(f"{outcome['code']}: {best['value']:.2f} ({name})")
                lines.append(
                    f"  {market['marketType']}: " + "; ".join(best_parts)
                )

            LOG.info(
                "Получена сводка %s — %s, рынков %d\n%s",
                event.get("homeTeamName", "?"),
                event.get("awayTeamName", "?"),
                len(comparison.get("markets", [])),
                "\n".join(lines) if lines else "  Рынки отсутствуют",
            )

    @staticmethod
    def _iso(value: datetime) -> str:
        return value.astimezone(timezone.utc).isoformat().replace("+00:00", "Z")



def positive_int(value: str) -> int:
    number = int(value)
    if number <= 0:
        raise argparse.ArgumentTypeError("значение должно быть больше нуля")
    return number


def non_negative_int(value: str) -> int:
    number = int(value)
    if number < 0:
        raise argparse.ArgumentTypeError("значение не может быть отрицательным")
    return number


def positive_float(value: str) -> float:
    number = float(value)
    if number <= 0:
        raise argparse.ArgumentTypeError("значение должно быть больше нуля")
    return number


def probability(value: str) -> float:
    number = float(value)
    if not 0.0 <= number <= 1.0:
        raise argparse.ArgumentTypeError("укажите вероятность от 0 до 1")
    return number


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=(
            "Имитация обновления букмекерских коэффициентов через REST API. "
            "Первый цикл выполняется сразу, следующие — через заданный интервал."
        )
    )
    parser.add_argument(
        "--api-url",
        default="http://localhost:8080/api/v1",
        help="базовый URL API (по умолчанию: %(default)s)",
    )
    parser.add_argument(
        "--interval",
        type=positive_float,
        default=120.0,
        help="интервал между циклами в секундах (по умолчанию: %(default)s)",
    )
    parser.add_argument(
        "--events",
        type=positive_int,
        default=4,
        help="количество событий в имитации (по умолчанию: %(default)s)",
    )
    parser.add_argument(
        "--max-age",
        type=non_negative_int,
        default=300,
        help="возраст свежих коэффициентов для сравнения в секундах (по умолчанию: %(default)s)",
    )
    parser.add_argument(
        "--seed",
        type=int,
        help="seed генератора случайных чисел для воспроизводимого сценария",
    )
    parser.add_argument(
        "--timeout",
        type=positive_float,
        default=20.0,
        help="таймаут одного HTTP-запроса в секундах (по умолчанию: %(default)s)",
    )
    parser.add_argument(
        "--unavailable-probability",
        type=probability,
        default=0.05,
        help="вероятность isAvailable=false от 0 до 1 (по умолчанию: %(default)s)",
    )
    parser.add_argument(
        "--once",
        action="store_true",
        help="выполнить только один цикл и завершить работу",
    )
    parser.add_argument(
        "--log-level",
        choices=("DEBUG", "INFO", "WARNING", "ERROR"),
        default="INFO",
        help="подробность журнала (по умолчанию: %(default)s)",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    logging.basicConfig(
        level=getattr(logging, args.log_level),
        format="%(asctime)s | %(levelname)s | %(message)s",
        datefmt="%Y-%m-%d %H:%M:%S",
    )

    stop_event = threading.Event()

    def request_stop(signum: int, _frame: Any) -> None:
        if stop_event.is_set():
            return
        LOG.info("Получен сигнал %s; завершение после текущего HTTP-запроса", signum)
        stop_event.set()

    for signum in (signal.SIGINT, signal.SIGTERM):
        signal.signal(signum, request_stop)

    api = RestApi(args.api_url, timeout=args.timeout)
    simulator = OddsSimulator(
        api,
        event_count=args.events,
        max_age_seconds=args.max_age,
        seed=args.seed,
        unavailable_probability=args.unavailable_probability,
    )

    LOG.info("API: %s", api.base_url)
    try:
        simulator.bootstrap()
    except RuntimeError as exc:
        LOG.error("Не удалось подготовить данные: %s", exc)
        return 1

    cycle = 0
    while not stop_event.is_set():
        cycle += 1
        LOG.info("Начат цикл %d", cycle)
        try:
            simulator.run_cycle()
        except RuntimeError as exc:
            LOG.error("Цикл %d завершился с ошибкой: %s", cycle, exc)
            if args.once:
                return 1

        if args.once:
            LOG.info("Однократный цикл завершён")
            return 0
        if stop_event.is_set():
            break

        LOG.info("Следующее обновление через %g сек.; остановка: Ctrl+C", args.interval)
        if stop_event.wait(args.interval):
            break

    LOG.info("Имитация остановлена")
    return 0


if __name__ == "__main__":
    sys.exit(main())

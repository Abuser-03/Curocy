-- =====================================================================
-- ЛР2: Базовая структура БД сервиса консолидации коэффициентов (PostgreSQL)
-- Соответствует OpenAPI 3.0 спецификации из ЛР1 (файл openapi(1).yaml)
-- =====================================================================

-- --- Виды спорта -------------------------------------------------------
CREATE TABLE sports (
    id         SERIAL PRIMARY KEY,
    code       VARCHAR(32) NOT NULL UNIQUE,
    name       VARCHAR(128) NOT NULL
);

-- --- Турниры / лиги ---------------------------------------------------
CREATE TABLE tournaments (
    id        SERIAL PRIMARY KEY,
    sport_id  INTEGER NOT NULL REFERENCES sports(id) ON DELETE CASCADE,
    name      VARCHAR(128) NOT NULL,
    country   VARCHAR(64)
);

-- --- Команды ----------------------------------------------------------
CREATE TABLE teams (
    id        SERIAL PRIMARY KEY,
    sport_id  INTEGER NOT NULL REFERENCES sports(id) ON DELETE CASCADE,
    name      VARCHAR(128) NOT NULL
);

-- --- Букмекерские конторы (источники данных) --------------------------
CREATE TABLE bookmakers (
    id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    name             VARCHAR(64) NOT NULL UNIQUE,
    site_url         TEXT NOT NULL,
    is_active        BOOLEAN NOT NULL DEFAULT true,
    poll_interval_sec INTEGER NOT NULL DEFAULT 30
        CHECK (poll_interval_sec BETWEEN 5 AND 3600)
);

-- --- CSS/XPath-крючки -------------------------------------------------
CREATE TABLE selectors (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    validated_at  TIMESTAMPTZ,
    bookmaker_id  UUID NOT NULL REFERENCES bookmakers(id) ON DELETE CASCADE,
    page_type     VARCHAR(32) NOT NULL CHECK (page_type IN ('event_list', 'event_page')),
    target_field  VARCHAR(32) NOT NULL CHECK (target_field IN (
        'event_name', 'event_link', 'start_time', 'market_name', 'outcome_name', 'odds_value'
    )),
    kind          VARCHAR(8) NOT NULL CHECK (kind IN ('css', 'xpath')),
    expression    TEXT NOT NULL CHECK (length(expression) <= 1024),
    status        VARCHAR(16) NOT NULL DEFAULT 'candidate' CHECK (status IN ('candidate', 'active', 'invalid')),
    generated_by  VARCHAR(16) NOT NULL CHECK (generated_by IN ('llm', 'manual'))
);

-- --- События (матчи) --------------------------------------------------
CREATE TABLE events (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    sport_id       INTEGER NOT NULL REFERENCES sports(id),
    tournament_id  INTEGER NOT NULL REFERENCES tournaments(id),
    home_team_id   INTEGER NOT NULL REFERENCES teams(id),
    away_team_id   INTEGER NOT NULL REFERENCES teams(id),
    tournament_name VARCHAR(128) NOT NULL,
    home_team_name  VARCHAR(128) NOT NULL,
    away_team_name  VARCHAR(128) NOT NULL,
    start_time     TIMESTAMPTZ NOT NULL,
    status         VARCHAR(16) NOT NULL DEFAULT 'scheduled' CHECK (status IN ('scheduled', 'live', 'finished', 'cancelled')),
    CONSTRAINT teams_must_differ CHECK (home_team_id <> away_team_id)
);

-- --- Представление события на сайте БК (связь M:N событие ↔ БК) -------
CREATE TABLE event_sources (
    bookmaker_id UUID NOT NULL REFERENCES bookmakers(id) ON DELETE CASCADE,
    event_id     UUID NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    external_name VARCHAR(255) NOT NULL,
    external_url  TEXT NOT NULL,
    last_seen_at  TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (bookmaker_id, event_id)
);

-- --- Рынки события ----------------------------------------------------
CREATE TABLE markets (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    event_id    UUID NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    market_type VARCHAR(32) NOT NULL CHECK (market_type IN ('1x2', 'double_chance', 'total', 'handicap', 'btts')),
    period      VARCHAR(32) NOT NULL CHECK (period IN ('regular', 'with_overtime', 'first_half')),
    line        DOUBLE PRECISION,
    CONSTRAINT unique_market_per_event UNIQUE (event_id, market_type, period, line),
    CONSTRAINT line_required_for_total_handicap CHECK (
        (market_type IN ('total', 'handicap') AND line IS NOT NULL) OR
        (market_type NOT IN ('total', 'handicap') AND line IS NULL)
    )
);

-- --- Исходы рынка -----------------------------------------------------
CREATE TABLE outcomes (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    market_id  UUID NOT NULL REFERENCES markets(id) ON DELETE CASCADE,
    code       VARCHAR(16) NOT NULL CHECK (code IN (
        '1', 'X', '2', '1X', '12', 'X2', 'over', 'under', 'home', 'away', 'yes', 'no'
    )),
    CONSTRAINT unique_outcome_code_per_market UNIQUE (market_id, code)
);

-- --- Снимки коэффициентов ---------------------------------------------
CREATE TABLE odds (
    id            BIGSERIAL PRIMARY KEY,
    outcome_id    UUID NOT NULL REFERENCES outcomes(id) ON DELETE CASCADE,
    bookmaker_id  UUID NOT NULL REFERENCES bookmakers(id) ON DELETE CASCADE,
    value         DOUBLE PRECISION NOT NULL CHECK (value > 1),
    collected_at  TIMESTAMPTZ NOT NULL,
    is_available  BOOLEAN NOT NULL DEFAULT true
);

-- Индекс для быстрого получения последнего снимка по паре (исход × БК)
CREATE INDEX idx_odds_latest_per_outcome_bookmaker
    ON odds (outcome_id, bookmaker_id, collected_at DESC, id DESC);

-- Индексы для фильтрации и сортировки событий
CREATE INDEX idx_events_sport ON events(sport_id);
CREATE INDEX idx_events_tournament ON events(tournament_id);
CREATE INDEX idx_events_start_time ON events(start_time);

-- Индексы для поиска коэффициентов
CREATE INDEX idx_odds_outcome ON odds(outcome_id);
CREATE INDEX idx_odds_bookmaker ON odds(bookmaker_id);

-- Включение расширения pgcrypto для gen_random_uuid() (если ещё не включено)
-- CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- =====================================================================
-- ЛР2: Демонстрационные данные (seed) для проверки работы сервиса
-- =====================================================================

-- Виды спорта
INSERT INTO sports (code, name) VALUES
('football', 'Футбол'),
('hockey', 'Хоккей'),
('tennis', 'Теннис');

-- Турниры
INSERT INTO tournaments (sport_id, name, country) VALUES
(1, 'Российская Премьер-лига', 'Россия'),
(1, 'Английская Премьер-лига', 'Англия'),
(2, 'КХЛ', 'Россия');

-- Команды (Футбол, sport_id = 1)
INSERT INTO teams (sport_id, name) VALUES
(1, 'Спартак Москва'),
(1, 'Зенит'),
(1, 'ЦСКА Москва'),
(1, 'Локомотив Москва');
-- хуй знает просто нахуярил через ллм было похуй)
-- Букмекеры
INSERT INTO bookmakers (name, site_url, is_active, poll_interval_sec) VALUES
('Fonbet', 'https://www.fon.bet', true, 30),
('BetBoom', 'https://betboom.ru', true, 30),
('Liga Stavok', 'https://www.ligastavok.ru', true, 60);

-- Событие: Спартак — Зенит, РПЛ
INSERT INTO events (
    sport_id, tournament_id, home_team_id, away_team_id,
    tournament_name, home_team_name, away_team_name, start_time, status
) VALUES
(1, 1, 1, 2, 'Российская Премьер-лига', 'Спартак Москва', 'Зенит', '2026-11-15T16:30:00+03:00', 'scheduled');

-- Представления события на сайтах БК
INSERT INTO event_sources (bookmaker_id, event_id, external_name, external_url, last_seen_at)
SELECT id, (SELECT id FROM events WHERE home_team_name = 'Спартак Москва' AND away_team_name = 'Зенит'),
       'Спартак М. — Зенит', 'https://www.fon.bet/sports/football/12345', now()
FROM bookmakers WHERE name = 'Fonbet';

INSERT INTO event_sources (bookmaker_id, event_id, external_name, external_url, last_seen_at)
SELECT id, (SELECT id FROM events WHERE home_team_name = 'Спартак Москва' AND away_team_name = 'Зенит'),
       'Спартак — Зенит', 'https://betboom.ru/sport/football/67890', now()
FROM bookmakers WHERE name = 'BetBoom';

-- Рынок 1X2, основное время
INSERT INTO markets (event_id, market_type, period, line)
SELECT id, '1x2', 'regular', NULL
FROM events WHERE home_team_name = 'Спартак Москва' AND away_team_name = 'Зенит';

-- Исходы рынка 1X2
INSERT INTO outcomes (market_id, code)
SELECT m.id, '1' FROM markets m WHERE m.event_id = (SELECT id FROM events WHERE home_team_name = 'Спартак Москва' AND away_team_name = 'Зенит');
INSERT INTO outcomes (market_id, code)
SELECT m.id, 'X' FROM markets m WHERE m.event_id = (SELECT id FROM events WHERE home_team_name = 'Спартак Москва' AND away_team_name = 'Зенит');
INSERT INTO outcomes (market_id, code)
SELECT m.id, '2' FROM markets m WHERE m.event_id = (SELECT id FROM events WHERE home_team_name = 'Спартак Москва' AND away_team_name = 'Зенит');

-- Крючки (примера для Fonbet)
INSERT INTO selectors (bookmaker_id, page_type, target_field, kind, expression, status, generated_by)
SELECT id, 'event_page', 'odds_value', 'css', 'div.event-row span.odds-value', 'active', 'manual'
FROM bookmakers WHERE name = 'Fonbet';

INSERT INTO selectors (bookmaker_id, page_type, target_field, kind, expression, status, generated_by)
SELECT id, 'event_page', 'event_name', 'css', 'div.event-name', 'active', 'llm'
FROM bookmakers WHERE name = 'Fonbet';

-- Снимки коэффициентов (разная свежесть для демонстрации ageSeconds)
INSERT INTO odds (outcome_id, bookmaker_id, value, collected_at, is_available)
SELECT o.id, b.id, 1.85, now() - interval '10 seconds', true
FROM outcomes o
JOIN markets m ON o.market_id = m.id
JOIN events e ON m.event_id = e.id
JOIN bookmakers b ON b.name = 'Fonbet'
WHERE e.home_team_name = 'Спартак Москва' AND e.away_team_name = 'Зенит' AND o.code = '1';

INSERT INTO odds (outcome_id, bookmaker_id, value, collected_at, is_available)
SELECT o.id, b.id, 1.91, now() - interval '45 seconds', true
FROM outcomes o
JOIN markets m ON o.market_id = m.id
JOIN events e ON m.event_id = e.id
JOIN bookmakers b ON b.name = 'BetBoom'
WHERE e.home_team_name = 'Спартак Москва' AND e.away_team_name = 'Зенит' AND o.code = '1';

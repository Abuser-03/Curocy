//! DAO для событий (events). CRUD + вложенные sources.

use crate::dto::EventInput;
use crate::error::{AppError, AppResult};
use crate::models::{Event, EventSource};
use sqlx::PgPool;
use uuid::Uuid;

/// Денормализованные имена, подтянутые из справочников.
#[derive(sqlx::FromRow)]
struct EventNames {
    sport_id: i32,
    tournament_name: String,
    home_team_name: String,
    away_team_name: String,
}

async fn resolve_names(
    pool: &PgPool,
    tournament_id: i32,
    home_team_id: i32,
    away_team_id: i32,
) -> AppResult<EventNames> {
    sqlx::query_as::<_, EventNames>(
        r#"SELECT t.name as tournament_name, h.name as home_team_name, a.name as away_team_name, t.sport_id
           FROM tournaments t, teams h, teams a
           WHERE t.id = $1 AND h.id = $2 AND a.id = $3"#,
    )
    .bind(tournament_id)
    .bind(home_team_id)
    .bind(away_team_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::BadRequest("турнир или команды не найдены".into()))
}

/// Фильтры и пагинация списка событий.
pub struct EventFilter {
    pub sport_id: Option<i32>,
    pub tournament_id: Option<i32>,
    pub status: Option<String>,
    pub from: Option<chrono::DateTime<chrono::Utc>>,
    pub to: Option<chrono::DateTime<chrono::Utc>>,
    pub order_by: Option<String>,
    pub sort: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

pub async fn all_events(pool: &PgPool, filter: EventFilter) -> AppResult<Vec<Event>> {
    let EventFilter {
        sport_id,
        tournament_id,
        status,
        from,
        to,
        order_by,
        sort,
        limit,
        offset,
    } = filter;

    // Сортировка только по белому списку — пользовательский ввод не попадает в SQL.
    let order_column = match order_by.as_deref() {
        Some("createdAt") => "created_at",
        _ => "start_time",
    };
    let order_direction = if sort.as_deref() == Some("desc") {
        "DESC"
    } else {
        "ASC"
    };
    let sql = format!(
        r#"SELECT id, created_at, sport_id, tournament_name, home_team_name, away_team_name,
                  tournament_id, home_team_id, away_team_id, start_time, status
           FROM events
           WHERE ($1::int IS NULL OR sport_id = $1)
             AND ($2::int IS NULL OR tournament_id = $2)
             AND ($3::text IS NULL OR status = $3)
             AND ($4::timestamptz IS NULL OR start_time >= $4)
             AND ($5::timestamptz IS NULL OR start_time <= $5)
           ORDER BY {order_column} {order_direction}
           LIMIT $6 OFFSET $7"#
    );

    let mut rows = sqlx::query_as::<_, Event>(&sql)
        .bind(sport_id)
        .bind(tournament_id)
        .bind(status)
        .bind(from)
        .bind(to)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await?;

    for event in &mut rows {
        event.sources = event_sources(pool, event.id).await?;
    }
    Ok(rows)
}

pub async fn fetch_event_or_cry(pool: &PgPool, id: Uuid) -> AppResult<Event> {
    let row = sqlx::query_as::<_, Event>(
        "SELECT id, created_at, sport_id, tournament_name, home_team_name, away_team_name, tournament_id, home_team_id, away_team_id, start_time, status FROM events WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let mut event = row.ok_or_else(|| AppError::NotFound(format!("событие {} не найдено", id)))?;
    event.sources = event_sources(pool, id).await?;
    Ok(event)
}

pub async fn spawn_event(pool: &PgPool, input: EventInput) -> AppResult<Event> {
    let id = Uuid::new_v4();
    let names = resolve_names(
        pool,
        input.tournament_id,
        input.home_team_id,
        input.away_team_id,
    )
    .await?;

    let row = sqlx::query_as::<_, Event>(
        r#"INSERT INTO events (id, sport_id, tournament_id, home_team_id, away_team_id,
                               tournament_name, home_team_name, away_team_name, start_time, status)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
           RETURNING id, created_at, sport_id, tournament_name, home_team_name, away_team_name,
                     tournament_id, home_team_id, away_team_id, start_time, status"#,
    )
    .bind(id)
    .bind(names.sport_id)
    .bind(input.tournament_id)
    .bind(input.home_team_id)
    .bind(input.away_team_id)
    .bind(names.tournament_name)
    .bind(names.home_team_name)
    .bind(names.away_team_name)
    .bind(input.start_time)
    .bind(input.status.unwrap_or_else(|| "scheduled".into()))
    .fetch_one(pool)
    .await?;
    Ok(row)
}

pub async fn patch_event(pool: &PgPool, id: Uuid, input: EventInput) -> AppResult<Event> {
    let _ = fetch_event_or_cry(pool, id).await?;
    let names = resolve_names(
        pool,
        input.tournament_id,
        input.home_team_id,
        input.away_team_id,
    )
    .await?;

    let row = sqlx::query_as::<_, Event>(
        r#"UPDATE events
           SET sport_id = $2, tournament_id = $3, home_team_id = $4, away_team_id = $5,
               tournament_name = $6, home_team_name = $7, away_team_name = $8,
               start_time = $9, status = $10
           WHERE id = $1
           RETURNING id, created_at, sport_id, tournament_name, home_team_name, away_team_name,
                     tournament_id, home_team_id, away_team_id, start_time, status"#,
    )
    .bind(id)
    .bind(names.sport_id)
    .bind(input.tournament_id)
    .bind(input.home_team_id)
    .bind(input.away_team_id)
    .bind(names.tournament_name)
    .bind(names.home_team_name)
    .bind(names.away_team_name)
    .bind(input.start_time)
    .bind(input.status.unwrap_or_else(|| "scheduled".into()))
    .fetch_one(pool)
    .await?;
    let mut event = row;
    event.sources = event_sources(pool, id).await?;
    Ok(event)
}

pub async fn yeet_event(pool: &PgPool, id: Uuid) -> AppResult<Event> {
    let row = fetch_event_or_cry(pool, id).await?;
    sqlx::query("DELETE FROM events WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(row)
}

/// Источники события (ссылки на сайты БК).
pub async fn event_sources(pool: &PgPool, event_id: Uuid) -> AppResult<Vec<EventSource>> {
    let rows = sqlx::query_as::<_, EventSource>(
        "SELECT bookmaker_id, external_name, external_url, last_seen_at FROM event_sources WHERE event_id = $1",
    )
    .bind(event_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

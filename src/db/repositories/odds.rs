//! DAO для снимков коэффициентов. CRUD + latestOnly.

use crate::dto::OddsInput;
use crate::error::{AppError, AppResult};
use crate::models::Odds;
use sqlx::PgPool;
use uuid::Uuid;

pub async fn all_odds(
    pool: &PgPool,
    event_id: Option<Uuid>,
    outcome_id: Option<Uuid>,
    bookmaker_id: Option<Uuid>,
    latest_only: bool,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<Odds>> {
    let rows = if latest_only {
        sqlx::query_as::<_, Odds>(
            r#"SELECT DISTINCT ON (o.outcome_id, o.bookmaker_id)
                      o.id, o.outcome_id, o.bookmaker_id, o.value, o.collected_at, o.is_available
               FROM odds o
               JOIN outcomes oc ON oc.id = o.outcome_id
               JOIN markets m ON m.id = oc.market_id
               WHERE ($1::uuid IS NULL OR m.event_id = $1)
                 AND ($2::uuid IS NULL OR o.outcome_id = $2)
                 AND ($3::uuid IS NULL OR o.bookmaker_id = $3)
               ORDER BY o.outcome_id, o.bookmaker_id, o.collected_at DESC, o.id DESC
               LIMIT $4 OFFSET $5"#,
        )
        .bind(event_id)
        .bind(outcome_id)
        .bind(bookmaker_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as::<_, Odds>(
            r#"SELECT o.id, o.outcome_id, o.bookmaker_id, o.value, o.collected_at, o.is_available
               FROM odds o
               JOIN outcomes oc ON oc.id = o.outcome_id
               JOIN markets m ON m.id = oc.market_id
               WHERE ($1::uuid IS NULL OR m.event_id = $1)
                 AND ($2::uuid IS NULL OR o.outcome_id = $2)
                 AND ($3::uuid IS NULL OR o.bookmaker_id = $3)
               ORDER BY o.collected_at DESC
               LIMIT $4 OFFSET $5"#,
        )
        .bind(event_id)
        .bind(outcome_id)
        .bind(bookmaker_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await?
    };
    Ok(rows)
}

pub async fn fetch_odds_or_cry(pool: &PgPool, id: i64) -> AppResult<Odds> {
    let row = sqlx::query_as::<_, Odds>(
        "SELECT id, outcome_id, bookmaker_id, value, collected_at, is_available FROM odds WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    row.ok_or_else(|| AppError::NotFound(format!("снимок {} не найден", id)))
}

pub async fn spawn_odds(pool: &PgPool, input: OddsInput) -> AppResult<Odds> {
    let row = sqlx::query_as::<_, Odds>(
        r#"INSERT INTO odds (outcome_id, bookmaker_id, value, collected_at, is_available)
           VALUES ($1, $2, $3, $4, $5)
           RETURNING id, outcome_id, bookmaker_id, value, collected_at, is_available"#,
    )
    .bind(input.outcome_id)
    .bind(input.bookmaker_id)
    .bind(input.value)
    .bind(input.collected_at)
    .bind(input.is_available.unwrap_or(true))
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db_err) = e {
            if db_err.constraint().is_some() {
                return AppError::Conflict("исход или БК не найдены".into());
            }
        }
        AppError::Database(e)
    })?;
    Ok(row)
}

pub async fn patch_odds(pool: &PgPool, id: i64, input: OddsInput) -> AppResult<Odds> {
    let _ = fetch_odds_or_cry(pool, id).await?;
    let row = sqlx::query_as::<_, Odds>(
        r#"UPDATE odds SET outcome_id = $2, bookmaker_id = $3, value = $4, collected_at = $5, is_available = $6
           WHERE id = $1
           RETURNING id, outcome_id, bookmaker_id, value, collected_at, is_available"#,
    )
    .bind(id)
    .bind(input.outcome_id)
    .bind(input.bookmaker_id)
    .bind(input.value)
    .bind(input.collected_at)
    .bind(input.is_available.unwrap_or(true))
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db_err) = e {
            if db_err.constraint().is_some() {
                return AppError::Conflict("исход или БК не найдены".into());
            }
        }
        AppError::Database(e)
    })?;
    Ok(row)
}

pub async fn yeet_odds(pool: &PgPool, id: i64) -> AppResult<Odds> {
    let row = fetch_odds_or_cry(pool, id).await?;
    sqlx::query("DELETE FROM odds WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(row)
}

/// Последние коэффициенты для всех исходов рынка по выбранным БК.
pub async fn latest_odds_for_market(
    pool: &PgPool,
    market_id: Uuid,
    bookmaker_ids: &[Uuid],
) -> AppResult<Vec<Odds>> {
    let rows = sqlx::query_as::<_, Odds>(
        r#"SELECT DISTINCT ON (o.outcome_id, o.bookmaker_id)
                  o.id, o.outcome_id, o.bookmaker_id, o.value, o.collected_at, o.is_available
           FROM odds o
           JOIN outcomes oc ON o.outcome_id = oc.id
           WHERE oc.market_id = $1 AND o.bookmaker_id = ANY($2)
           ORDER BY o.outcome_id, o.bookmaker_id, o.collected_at DESC, o.id DESC"#,
    )
    .bind(market_id)
    .bind(bookmaker_ids)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

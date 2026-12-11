//! DAO для букмекеров. CRUD, пагинация, фильтр isActive.

use crate::dto::BookmakerInput;
use crate::error::{AppError, AppResult};
use crate::models::Bookmaker;
use sqlx::PgPool;
use uuid::Uuid;

/// Все БК с фильтром и пагинацией.
pub async fn all_bookies(
    pool: &PgPool,
    is_active: Option<bool>,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<Bookmaker>> {
    let rows = sqlx::query_as::<_, Bookmaker>(
        r#"SELECT id, created_at, name, site_url, is_active, poll_interval_sec
           FROM bookmakers
           WHERE ($1::boolean IS NULL OR is_active = $1)
           ORDER BY name
           LIMIT $2 OFFSET $3"#,
    )
    .bind(is_active)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Найти БК по id или 404.
pub async fn fetch_bookie_or_cry(pool: &PgPool, id: Uuid) -> AppResult<Bookmaker> {
    let row = sqlx::query_as::<_, Bookmaker>(
        "SELECT id, created_at, name, site_url, is_active, poll_interval_sec FROM bookmakers WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    row.ok_or_else(|| AppError::NotFound(format!("БК {} не найдена", id)))
}

/// Создать БК.
pub async fn spawn_bookie(pool: &PgPool, input: BookmakerInput) -> AppResult<Bookmaker> {
    let id = Uuid::new_v4();
    let row = sqlx::query_as::<_, Bookmaker>(
        r#"INSERT INTO bookmakers (id, name, site_url, is_active, poll_interval_sec)
           VALUES ($1, $2, $3, $4, $5)
           RETURNING id, created_at, name, site_url, is_active, poll_interval_sec"#,
    )
    .bind(id)
    .bind(&input.name)
    .bind(&input.site_url)
    .bind(input.is_active.unwrap_or(true))
    .bind(input.poll_interval_sec.unwrap_or(30))
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db_err) = e {
            if db_err.constraint() == Some("bookmakers_name_key") {
                return AppError::Conflict(format!("БК с именем '{}' уже есть", input.name));
            }
        }
        AppError::Database(e)
    })?;
    Ok(row)
}

/// Обновить БК.
pub async fn patch_bookie(pool: &PgPool, id: Uuid, input: BookmakerInput) -> AppResult<Bookmaker> {
    let _ = fetch_bookie_or_cry(pool, id).await?;
    let row = sqlx::query_as::<_, Bookmaker>(
        r#"UPDATE bookmakers
           SET name = $2, site_url = $3, is_active = $4, poll_interval_sec = $5
           WHERE id = $1
           RETURNING id, created_at, name, site_url, is_active, poll_interval_sec"#,
    )
    .bind(id)
    .bind(&input.name)
    .bind(&input.site_url)
    .bind(input.is_active.unwrap_or(true))
    .bind(input.poll_interval_sec.unwrap_or(30))
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db_err) = e {
            if db_err.constraint() == Some("bookmakers_name_key") {
                return AppError::Conflict(format!("БК с именем '{}' уже есть", input.name));
            }
        }
        AppError::Database(e)
    })?;
    Ok(row)
}

/// Удалить БК (каскадно сносятся крючки, event_sources, odds).
pub async fn yeet_bookie(pool: &PgPool, id: Uuid) -> AppResult<Bookmaker> {
    let row = fetch_bookie_or_cry(pool, id).await?;
    sqlx::query("DELETE FROM bookmakers WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(row)
}

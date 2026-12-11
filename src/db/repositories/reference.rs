//! DAO для справочников: виды спорта, турниры, команды.

use crate::error::AppResult;
use crate::models::{Sport, Team, Tournament};
use sqlx::PgPool;

pub async fn all_sports(pool: &PgPool) -> AppResult<Vec<Sport>> {
    let rows = sqlx::query_as::<_, Sport>("SELECT id, code, name FROM sports ORDER BY id")
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

pub async fn all_tournaments(
    pool: &PgPool,
    sport_id: Option<i32>,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<Tournament>> {
    let rows = sqlx::query_as::<_, Tournament>(
        r#"SELECT id, sport_id, name, country
           FROM tournaments
           WHERE ($1::int IS NULL OR sport_id = $1)
           ORDER BY sport_id, name
           LIMIT $2 OFFSET $3"#,
    )
    .bind(sport_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn all_teams(
    pool: &PgPool,
    sport_id: Option<i32>,
    name: Option<String>,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<Team>> {
    let rows = sqlx::query_as::<_, Team>(
        r#"SELECT id, sport_id, name
           FROM teams
           WHERE ($1::int IS NULL OR sport_id = $1)
             AND ($2::text IS NULL OR name ILIKE '%' || $2 || '%')
           ORDER BY sport_id, name
           LIMIT $3 OFFSET $4"#,
    )
    .bind(sport_id)
    .bind(name)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

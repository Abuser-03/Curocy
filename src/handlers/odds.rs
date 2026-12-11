//! Handlers для /odds.

use crate::db::repositories::odds::*;
use crate::dto::{paginate, OddsInput};
use crate::error::AppResult;
use crate::handlers::validate;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Json,
    routing::get,
    Router,
};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

pub fn router() -> Router<PgPool> {
    Router::new()
        .route("/", get(all_odds_handler).post(spawn_odds_handler))
        .route(
            "/{id}",
            get(fetch_odds_handler)
                .put(patch_odds_handler)
                .delete(yeet_odds_handler),
        )
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    limit: Option<i64>,
    offset: Option<i64>,
    #[serde(alias = "eventId")]
    event_id: Option<Uuid>,
    #[serde(alias = "outcomeId")]
    outcome_id: Option<Uuid>,
    #[serde(alias = "bookmakerId")]
    bookmaker_id: Option<Uuid>,
    #[serde(alias = "latestOnly")]
    latest_only: Option<bool>,
}

async fn all_odds_handler(
    State(pool): State<PgPool>,
    Query(query): Query<ListQuery>,
) -> AppResult<Json<Vec<crate::models::Odds>>> {
    let (limit, offset) = paginate(query.limit, query.offset);
    let rows = all_odds(
        &pool,
        query.event_id,
        query.outcome_id,
        query.bookmaker_id,
        query.latest_only.unwrap_or(true),
        limit,
        offset,
    )
    .await?;
    Ok(Json(rows))
}

async fn fetch_odds_handler(
    State(pool): State<PgPool>,
    Path(id): Path<i64>,
) -> AppResult<Json<crate::models::Odds>> {
    let row = fetch_odds_or_cry(&pool, id).await?;
    Ok(Json(row))
}

async fn spawn_odds_handler(
    State(pool): State<PgPool>,
    Json(input): Json<OddsInput>,
) -> AppResult<(StatusCode, Json<crate::models::Odds>)> {
    validate(&input)?;
    let row = spawn_odds(&pool, input).await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn patch_odds_handler(
    State(pool): State<PgPool>,
    Path(id): Path<i64>,
    Json(input): Json<OddsInput>,
) -> AppResult<Json<crate::models::Odds>> {
    validate(&input)?;
    let row = patch_odds(&pool, id, input).await?;
    Ok(Json(row))
}

async fn yeet_odds_handler(
    State(pool): State<PgPool>,
    Path(id): Path<i64>,
) -> AppResult<Json<crate::models::Odds>> {
    let row = yeet_odds(&pool, id).await?;
    Ok(Json(row))
}

//! Handlers для /markets и /events/{eventId}/markets.

use crate::db::repositories::events;
use crate::db::repositories::markets::*;
use crate::dto::{paginate, MarketInput};
use crate::error::AppResult;
use crate::handlers::validate;
use crate::models::Market;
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
        .route("/", get(all_markets_handler).post(spawn_market_handler))
        .route(
            "/{id}",
            get(fetch_market_handler)
                .put(patch_market_handler)
                .delete(yeet_market_handler),
        )
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    limit: Option<i64>,
    offset: Option<i64>,
    #[serde(alias = "eventId")]
    event_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
struct SpawnQuery {
    #[serde(alias = "eventId")]
    event_id: Uuid,
}

async fn load_outcomes(pool: &PgPool, rows: &mut [Market]) -> AppResult<()> {
    for market in rows {
        market.outcomes = outcomes_for_market(pool, market.id).await?;
    }
    Ok(())
}

async fn all_markets_handler(
    State(pool): State<PgPool>,
    Query(query): Query<ListQuery>,
) -> AppResult<Json<Vec<Market>>> {
    let (limit, offset) = paginate(query.limit, query.offset);
    let mut rows = all_markets(&pool, query.event_id, limit, offset).await?;
    load_outcomes(&pool, &mut rows).await?;
    Ok(Json(rows))
}

/// GET /events/{eventId}/markets из OpenAPI.
pub(crate) async fn list_event_markets_handler(
    State(pool): State<PgPool>,
    Path(event_id): Path<Uuid>,
) -> AppResult<Json<Vec<Market>>> {
    let _ = events::fetch_event_or_cry(&pool, event_id).await?;
    let mut rows = all_markets_for_event(&pool, event_id).await?;
    load_outcomes(&pool, &mut rows).await?;
    Ok(Json(rows))
}

async fn fetch_market_handler(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Market>> {
    let row = fetch_market_or_cry(&pool, id).await?;
    Ok(Json(row))
}

async fn spawn_market_handler(
    State(pool): State<PgPool>,
    Query(query): Query<SpawnQuery>,
    Json(input): Json<MarketInput>,
) -> AppResult<(StatusCode, Json<Market>)> {
    validate(&input)?;
    let row = spawn_market_with_outcomes(&pool, query.event_id, input).await?;
    Ok((StatusCode::CREATED, Json(row)))
}

/// POST /events/{eventId}/markets из OpenAPI.
pub(crate) async fn spawn_event_market_handler(
    State(pool): State<PgPool>,
    Path(event_id): Path<Uuid>,
    Json(input): Json<MarketInput>,
) -> AppResult<(StatusCode, Json<Market>)> {
    validate(&input)?;
    let _ = events::fetch_event_or_cry(&pool, event_id).await?;
    let row = spawn_market_with_outcomes(&pool, event_id, input).await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn patch_market_handler(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
    Json(input): Json<MarketInput>,
) -> AppResult<Json<Market>> {
    validate(&input)?;
    let row = patch_market(&pool, id, input).await?;
    Ok(Json(row))
}

async fn yeet_market_handler(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Market>> {
    let row = yeet_market(&pool, id).await?;
    Ok(Json(row))
}

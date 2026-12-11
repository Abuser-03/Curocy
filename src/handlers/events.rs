//! Handlers для /events.

use crate::db::repositories::events::*;
use crate::dto::{paginate, EventInput};
use crate::error::AppResult;
use crate::handlers::{markets, validate};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Json,
    routing::get,
    Router,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

pub fn router() -> Router<PgPool> {
    Router::new()
        .route("/", get(all_events_handler).post(spawn_event_handler))
        .route(
            "/{id}",
            get(fetch_event_handler)
                .put(patch_event_handler)
                .delete(yeet_event_handler),
        )
        .route(
            "/{event_id}/markets",
            get(markets::list_event_markets_handler).post(markets::spawn_event_market_handler),
        )
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    limit: Option<i64>,
    offset: Option<i64>,
    #[serde(alias = "sportId")]
    sport_id: Option<i32>,
    #[serde(alias = "tournamentId")]
    tournament_id: Option<i32>,
    status: Option<String>,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    #[serde(alias = "orderBy")]
    order_by: Option<String>,
    sort: Option<String>,
}

async fn all_events_handler(
    State(pool): State<PgPool>,
    Query(query): Query<ListQuery>,
) -> AppResult<Json<Vec<crate::models::Event>>> {
    let (limit, offset) = paginate(query.limit, query.offset);
    let rows = all_events(
        &pool,
        EventFilter {
            sport_id: query.sport_id,
            tournament_id: query.tournament_id,
            status: query.status,
            from: query.from,
            to: query.to,
            order_by: query.order_by,
            sort: query.sort,
            limit,
            offset,
        },
    )
    .await?;
    Ok(Json(rows))
}

async fn fetch_event_handler(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<crate::models::Event>> {
    let row = fetch_event_or_cry(&pool, id).await?;
    Ok(Json(row))
}

async fn spawn_event_handler(
    State(pool): State<PgPool>,
    Json(input): Json<EventInput>,
) -> AppResult<(StatusCode, Json<crate::models::Event>)> {
    validate(&input)?;
    let row = spawn_event(&pool, input).await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn patch_event_handler(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
    Json(input): Json<EventInput>,
) -> AppResult<Json<crate::models::Event>> {
    validate(&input)?;
    let row = patch_event(&pool, id, input).await?;
    Ok(Json(row))
}

async fn yeet_event_handler(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<crate::models::Event>> {
    let row = yeet_event(&pool, id).await?;
    Ok(Json(row))
}

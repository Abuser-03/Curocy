//! Handlers для /bookmakers.

use crate::db::repositories::bookmakers::*;
use crate::dto::{paginate, BookmakerInput};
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
        .route("/", get(all_bookies_handler).post(spawn_bookie_handler))
        .route(
            "/{id}",
            get(fetch_bookie_handler)
                .put(patch_bookie_handler)
                .delete(yeet_bookie_handler),
        )
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    limit: Option<i64>,
    offset: Option<i64>,
    #[serde(alias = "isActive")]
    is_active: Option<bool>,
}

async fn all_bookies_handler(
    State(pool): State<PgPool>,
    Query(query): Query<ListQuery>,
) -> AppResult<Json<Vec<crate::models::Bookmaker>>> {
    let (limit, offset) = paginate(query.limit, query.offset);
    let rows = all_bookies(&pool, query.is_active, limit, offset).await?;
    Ok(Json(rows))
}

async fn fetch_bookie_handler(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<crate::models::Bookmaker>> {
    let row = fetch_bookie_or_cry(&pool, id).await?;
    Ok(Json(row))
}

async fn spawn_bookie_handler(
    State(pool): State<PgPool>,
    Json(input): Json<BookmakerInput>,
) -> AppResult<(StatusCode, Json<crate::models::Bookmaker>)> {
    validate(&input)?;
    let row = spawn_bookie(&pool, input).await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn patch_bookie_handler(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
    Json(input): Json<BookmakerInput>,
) -> AppResult<Json<crate::models::Bookmaker>> {
    validate(&input)?;
    let row = patch_bookie(&pool, id, input).await?;
    Ok(Json(row))
}

async fn yeet_bookie_handler(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<crate::models::Bookmaker>> {
    let row = yeet_bookie(&pool, id).await?;
    Ok(Json(row))
}

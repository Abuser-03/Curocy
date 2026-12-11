//! Handlers для /selectors.

use crate::db::repositories::selectors::*;
use crate::dto::{paginate, SelectorInput};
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
        .route("/", get(all_hooks_handler).post(spawn_hook_handler))
        .route(
            "/{id}",
            get(fetch_hook_handler)
                .put(patch_hook_handler)
                .delete(yeet_hook_handler),
        )
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    limit: Option<i64>,
    offset: Option<i64>,
    #[serde(alias = "bookmakerId")]
    bookmaker_id: Option<Uuid>,
    status: Option<String>,
}

async fn all_hooks_handler(
    State(pool): State<PgPool>,
    Query(query): Query<ListQuery>,
) -> AppResult<Json<Vec<crate::models::Selector>>> {
    let (limit, offset) = paginate(query.limit, query.offset);
    let rows = all_hooks(&pool, query.bookmaker_id, query.status, limit, offset).await?;
    Ok(Json(rows))
}

async fn fetch_hook_handler(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<crate::models::Selector>> {
    let row = fetch_hook_or_cry(&pool, id).await?;
    Ok(Json(row))
}

async fn spawn_hook_handler(
    State(pool): State<PgPool>,
    Json(input): Json<SelectorInput>,
) -> AppResult<(StatusCode, Json<crate::models::Selector>)> {
    validate(&input)?;
    let row = spawn_hook(&pool, input).await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn patch_hook_handler(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
    Json(input): Json<SelectorInput>,
) -> AppResult<Json<crate::models::Selector>> {
    validate(&input)?;
    let row = patch_hook(&pool, id, input).await?;
    Ok(Json(row))
}

async fn yeet_hook_handler(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<crate::models::Selector>> {
    let row = yeet_hook(&pool, id).await?;
    Ok(Json(row))
}

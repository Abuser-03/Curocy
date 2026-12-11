//! Handlers для справочников: /sports, /tournaments, /teams.

use crate::db::repositories::reference::*;
use crate::dto::paginate;
use crate::error::AppResult;
use axum::{
    extract::{Query, State},
    response::Json,
    routing::get,
    Router,
};
use serde::Deserialize;
use sqlx::PgPool;

pub fn router() -> Router<PgPool> {
    Router::new()
        .route("/sports", get(list_sports_handler))
        .route("/tournaments", get(list_tournaments_handler))
        .route("/teams", get(list_teams_handler))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TournamentQuery {
    #[serde(alias = "sport_id")]
    sport_id: Option<i32>,
    limit: Option<i64>,
    offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TeamQuery {
    #[serde(alias = "sport_id")]
    sport_id: Option<i32>,
    name: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn list_sports_handler(
    State(pool): State<PgPool>,
) -> AppResult<Json<Vec<crate::models::Sport>>> {
    let rows = all_sports(&pool).await?;
    Ok(Json(rows))
}

async fn list_tournaments_handler(
    State(pool): State<PgPool>,
    Query(query): Query<TournamentQuery>,
) -> AppResult<Json<Vec<crate::models::Tournament>>> {
    let (limit, offset) = paginate(query.limit, query.offset);
    let rows = all_tournaments(&pool, query.sport_id, limit, offset).await?;
    Ok(Json(rows))
}

async fn list_teams_handler(
    State(pool): State<PgPool>,
    Query(query): Query<TeamQuery>,
) -> AppResult<Json<Vec<crate::models::Team>>> {
    let (limit, offset) = paginate(query.limit, query.offset);
    let rows = all_teams(&pool, query.sport_id, query.name, limit, offset).await?;
    Ok(Json(rows))
}

//! Handlers для GET /events/{eventId}/comparison и .pdf — сводная таблица.

use crate::db::repositories::{events, markets, odds};
use crate::error::{AppError, AppResult};
use crate::models::{BookmakerRef, EventComparison};
use crate::services::{build_comparison, pdf};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::header,
    response::{Json, Response},
    routing::get,
    Router,
};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

pub fn router() -> Router<PgPool> {
    Router::new()
        .route("/{id}/comparison", get(comparison_handler))
        .route("/{id}/comparison.pdf", get(comparison_pdf_handler))
}

#[derive(Debug, Deserialize)]
struct ComparisonQuery {
    #[serde(alias = "bookmakerIds")]
    bookmaker_ids: Option<String>,
    #[serde(alias = "marketType")]
    market_type: Option<String>,
    #[serde(alias = "maxAgeSeconds")]
    max_age_seconds: Option<i64>,
}

async fn comparison_handler(
    State(pool): State<PgPool>,
    Path(event_id): Path<Uuid>,
    Query(query): Query<ComparisonQuery>,
) -> AppResult<Json<EventComparison>> {
    let (comparison, _) = load_comparison(&pool, event_id, &query).await?;
    Ok(Json(comparison))
}

async fn comparison_pdf_handler(
    State(pool): State<PgPool>,
    Path(event_id): Path<Uuid>,
    Query(query): Query<ComparisonQuery>,
) -> AppResult<Response> {
    let (comparison, max_age) = load_comparison(&pool, event_id, &query).await?;
    let bytes = pdf::render_comparison(&comparison, max_age)?;
    let filename = format!("comparison-{}.pdf", comparison.event.id);

    Response::builder()
        .header(header::CONTENT_TYPE, "application/pdf")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .body(Body::from(bytes))
        .map_err(|e| AppError::Internal(format!("не удалось собрать ответ PDF: {e}")))
}

/// Общая загрузка данных для JSON и PDF, чтобы отчёты не расходились.
async fn load_comparison(
    pool: &PgPool,
    event_id: Uuid,
    query: &ComparisonQuery,
) -> AppResult<(EventComparison, i64)> {
    let event = events::fetch_event_or_cry(pool, event_id).await?;
    let max_age = query.max_age_seconds.unwrap_or(300).max(0);
    let now = chrono::Utc::now();

    // Выбранные БК или все активные
    let bookmaker_ids: Vec<Uuid> = if let Some(ids_str) = &query.bookmaker_ids {
        ids_str
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .map(|s| {
                Uuid::parse_str(s.trim())
                    .map_err(|_| AppError::BadRequest("кривой UUID в bookmakerIds".into()))
            })
            .collect::<Result<Vec<_>, _>>()?
    } else {
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM bookmakers WHERE is_active = true")
            .fetch_all(pool)
            .await?
    };

    let bookmakers: Vec<BookmakerRef> = if bookmaker_ids.is_empty() {
        Vec::new()
    } else {
        sqlx::query_as::<_, BookmakerRef>(
            "SELECT id, name FROM bookmakers WHERE id = ANY($1) ORDER BY name",
        )
        .bind(&bookmaker_ids)
        .fetch_all(pool)
        .await?
    };

    let markets = markets::all_markets_for_event(pool, event_id).await?;
    let markets = if let Some(mt) = &query.market_type {
        markets
            .into_iter()
            .filter(|m| m.market_type.as_str() == mt.as_str())
            .collect()
    } else {
        markets
    };

    let mut all_outcomes = Vec::new();
    let mut all_odds = Vec::new();
    for market in &markets {
        all_outcomes.extend(markets::outcomes_for_market(pool, market.id).await?);
        all_odds.extend(odds::latest_odds_for_market(pool, market.id, &bookmaker_ids).await?);
    }

    let sources = event.sources.clone();

    let comparison = build_comparison(
        event,
        bookmakers,
        markets,
        all_outcomes,
        all_odds,
        sources,
        max_age,
        now,
    );

    Ok((comparison, max_age))
}

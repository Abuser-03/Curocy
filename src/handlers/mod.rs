//! HTTP handlers. Все 29 операций из OpenAPI spec.

pub mod bookmakers;
pub mod comparison;
pub mod events;
pub mod markets;
pub mod odds;
pub mod reference;
pub mod selectors;

use crate::error::{AppError, AppResult};
use axum::Router;
use sqlx::PgPool;
use validator::Validate;

/// Валидирует входной DTO и превращает ошибки в 400.
pub fn validate<T: Validate>(input: &T) -> AppResult<()> {
    input
        .validate()
        .map_err(|e| AppError::BadRequest(e.to_string()))
}

pub fn api_router() -> Router<PgPool> {
    Router::new()
        .merge(reference::router())
        .nest("/bookmakers", bookmakers::router())
        .nest("/selectors", selectors::router())
        .nest("/events", events::router().merge(comparison::router()))
        .nest("/markets", markets::router())
        .nest("/odds", odds::router())
}

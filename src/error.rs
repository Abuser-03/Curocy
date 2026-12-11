//! Единый тип ошибок API. Коды: 400, 404, 409, 500.

use axum::{
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use thiserror::Error;
use tracing::error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("не найдено: {0}")]
    NotFound(String),

    #[error("кривой запрос: {0}")]
    BadRequest(String),

    #[error("конфликт: {0}")]
    Conflict(String),

    #[error("внутренняя ошибка: {0}")]
    Internal(String),

    #[error("база упала: {0}")]
    Database(sqlx::Error),
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        use sqlx::error::ErrorKind;

        if let sqlx::Error::Database(db_err) = &e {
            return match db_err.kind() {
                ErrorKind::UniqueViolation => {
                    AppError::Conflict("нарушено ограничение уникальности".into())
                }
                ErrorKind::ForeignKeyViolation => {
                    AppError::Conflict("нарушена ссылочная целостность".into())
                }
                ErrorKind::NotNullViolation | ErrorKind::CheckViolation => {
                    AppError::BadRequest("данные не проходят ограничения БД".into())
                }
                _ => AppError::Database(e),
            };
        }

        AppError::Database(e)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (code, msg, status) = match &self {
            AppError::NotFound(m) => (404, m.clone(), axum::http::StatusCode::NOT_FOUND),
            AppError::BadRequest(m) => (400, m.clone(), axum::http::StatusCode::BAD_REQUEST),
            AppError::Conflict(m) => (409, m.clone(), axum::http::StatusCode::CONFLICT),
            AppError::Internal(m) => {
                error!("внутренняя: {}", m);
                (
                    500,
                    m.clone(),
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                )
            }
            AppError::Database(e) => {
                error!("база: {}", e);
                (
                    500,
                    format!("ошибка БД: {}", e),
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                )
            }
        };

        let body = Json(json!({ "code": code, "message": msg }));
        (status, body).into_response()
    }
}

pub type AppResult<T> = Result<T, AppError>;

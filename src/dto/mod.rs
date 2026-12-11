//! DTO для входящих запросов. Валидация через validator.

use chrono::{DateTime, Utc};
use serde::Deserialize;
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct BookmakerInput {
    #[validate(length(max = 64))]
    pub name: String,
    #[serde(alias = "site_url")]
    pub site_url: String,
    #[serde(default, alias = "is_active")]
    pub is_active: Option<bool>,
    #[serde(default, alias = "poll_interval_sec")]
    #[validate(range(min = 5, max = 3600))]
    pub poll_interval_sec: Option<i32>,
}

#[derive(Debug, Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct SelectorInput {
    #[serde(alias = "bookmaker_id")]
    pub bookmaker_id: Uuid,
    #[serde(alias = "page_type")]
    pub page_type: String,
    #[serde(alias = "target_field")]
    pub target_field: String,
    pub kind: String,
    #[validate(length(max = 1024))]
    pub expression: String,
    pub status: Option<String>,
    #[serde(alias = "generated_by")]
    pub generated_by: String,
}

#[derive(Debug, Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct EventInput {
    #[serde(alias = "tournament_id")]
    pub tournament_id: i32,
    #[serde(alias = "home_team_id")]
    pub home_team_id: i32,
    #[serde(alias = "away_team_id")]
    pub away_team_id: i32,
    #[serde(alias = "start_time")]
    pub start_time: DateTime<Utc>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct MarketInput {
    #[serde(alias = "market_type")]
    pub market_type: String,
    pub period: String,
    pub line: Option<f64>,
    #[validate(length(min = 2, max = 3))]
    pub outcomes: Vec<String>,
}

#[derive(Debug, Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct OddsInput {
    #[serde(alias = "outcome_id")]
    pub outcome_id: Uuid,
    #[serde(alias = "bookmaker_id")]
    pub bookmaker_id: Uuid,
    #[validate(range(min = 1.0))]
    pub value: f64,
    #[serde(alias = "collected_at")]
    pub collected_at: DateTime<Utc>,
    #[serde(default, alias = "is_available")]
    pub is_available: Option<bool>,
}

/// Нормализует query-параметры пагинации.
pub fn paginate(limit: Option<i64>, offset: Option<i64>) -> (i64, i64) {
    (
        limit.unwrap_or(50).clamp(1, 500),
        offset.unwrap_or(0).max(0),
    )
}

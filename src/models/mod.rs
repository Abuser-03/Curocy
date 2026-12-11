//! Доменные модели с sqlx::FromRow и serde.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Sport {
    pub id: i32,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Tournament {
    pub id: i32,
    pub sport_id: i32,
    pub name: String,
    pub country: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub id: i32,
    pub sport_id: i32,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Bookmaker {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub name: String,
    pub site_url: String,
    pub is_active: bool,
    pub poll_interval_sec: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Selector {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub validated_at: Option<DateTime<Utc>>,
    pub bookmaker_id: Uuid,
    pub page_type: String,
    pub target_field: String,
    pub kind: String,
    pub expression: String,
    pub status: String,
    pub generated_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub sport_id: i32,
    pub tournament_name: String,
    pub home_team_name: String,
    pub away_team_name: String,
    pub tournament_id: i32,
    pub home_team_id: i32,
    pub away_team_id: i32,
    pub start_time: DateTime<Utc>,
    pub status: String,
    /// Заполняется отдельным запросом, в самой таблице events нет.
    #[sqlx(skip)]
    #[serde(default)]
    pub sources: Vec<EventSource>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct EventSource {
    pub bookmaker_id: Uuid,
    pub external_name: String,
    pub external_url: String,
    pub last_seen_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Market {
    pub id: Uuid,
    pub event_id: Uuid,
    pub market_type: String,
    pub period: String,
    pub line: Option<f64>,
    /// Заполняется отдельным запросом, в самой таблице markets нет.
    #[sqlx(skip)]
    #[serde(default)]
    pub outcomes: Vec<Outcome>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub id: Uuid,
    #[serde(skip)]
    pub market_id: Uuid,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Odds {
    pub id: i64,
    pub outcome_id: Uuid,
    pub bookmaker_id: Uuid,
    pub value: f64,
    pub collected_at: DateTime<Utc>,
    pub is_available: bool,
}

// --- Модели сводной таблицы ---

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct BookmakerRef {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookmakerPrice {
    pub value: f64,
    pub collected_at: DateTime<Utc>,
    pub age_seconds: i64,
    pub is_available: bool,
    pub event_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BestPrice {
    pub bookmaker_id: Uuid,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutcomeComparison {
    pub outcome_id: Uuid,
    pub code: String,
    pub prices: std::collections::HashMap<Uuid, BookmakerPrice>,
    pub best: Option<BestPrice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketComparison {
    pub market_id: Uuid,
    pub market_type: String,
    pub period: String,
    pub line: Option<f64>,
    pub outcomes: Vec<OutcomeComparison>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventComparison {
    pub event: Event,
    pub generated_at: DateTime<Utc>,
    pub bookmakers: Vec<BookmakerRef>,
    pub markets: Vec<MarketComparison>,
}

//! Пул подключений и DAO-репозитории.

pub mod repositories;

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

pub async fn spawn_pool(database_url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await
}

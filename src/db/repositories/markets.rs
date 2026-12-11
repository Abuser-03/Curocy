//! DAO для рынков и исходов. Транзакционное создание рынка с исходами.

use crate::dto::MarketInput;
use crate::error::{AppError, AppResult};
use crate::models::{Market, Outcome};
use sqlx::PgPool;
use uuid::Uuid;

/// Плоский список рынков с необязательным фильтром по событию.
pub async fn all_markets(
    pool: &PgPool,
    event_id: Option<Uuid>,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<Market>> {
    let rows = sqlx::query_as::<_, Market>(
        r#"SELECT id, event_id, market_type, period, line
           FROM markets
           WHERE ($1::uuid IS NULL OR event_id = $1)
           ORDER BY event_id, market_type, period
           LIMIT $2 OFFSET $3"#,
    )
    .bind(event_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn all_markets_for_event(pool: &PgPool, event_id: Uuid) -> AppResult<Vec<Market>> {
    let rows = sqlx::query_as::<_, Market>(
        "SELECT id, event_id, market_type, period, line FROM markets WHERE event_id = $1 ORDER BY market_type, period",
    )
    .bind(event_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn fetch_market_or_cry(pool: &PgPool, id: Uuid) -> AppResult<Market> {
    let row = sqlx::query_as::<_, Market>(
        "SELECT id, event_id, market_type, period, line FROM markets WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let mut market = row.ok_or_else(|| AppError::NotFound(format!("рынок {} не найден", id)))?;
    market.outcomes = outcomes_for_market(pool, id).await?;
    Ok(market)
}

/// Создать рынок + исходы в одной транзакции.
pub async fn spawn_market_with_outcomes(
    pool: &PgPool,
    event_id: Uuid,
    input: MarketInput,
) -> AppResult<Market> {
    if input.outcomes.is_empty() {
        return Err(AppError::BadRequest("нужен хотя бы один исход".into()));
    }

    let mut tx = pool.begin().await?;
    let market_id = Uuid::new_v4();

    let market = sqlx::query_as::<_, Market>(
        r#"INSERT INTO markets (id, event_id, market_type, period, line)
           VALUES ($1, $2, $3, $4, $5)
           RETURNING id, event_id, market_type, period, line"#,
    )
    .bind(market_id)
    .bind(event_id)
    .bind(&input.market_type)
    .bind(&input.period)
    .bind(input.line)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db_err) = e {
            if db_err.constraint().is_some() {
                return AppError::Conflict("рынок с такими параметрами уже есть".into());
            }
        }
        AppError::Database(e)
    })?;

    for code in &input.outcomes {
        sqlx::query("INSERT INTO outcomes (id, market_id, code) VALUES ($1, $2, $3)")
            .bind(Uuid::new_v4())
            .bind(market_id)
            .bind(code)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                if let sqlx::Error::Database(ref db_err) = e {
                    if db_err.constraint().is_some() {
                        return AppError::Conflict(format!(
                            "некорректный или повторяющийся исход '{}'",
                            code
                        ));
                    }
                }
                AppError::Database(e)
            })?;
    }

    tx.commit().await?;
    let mut market = market;
    market.outcomes = outcomes_for_market(pool, market_id).await?;
    Ok(market)
}

pub async fn patch_market(pool: &PgPool, id: Uuid, input: MarketInput) -> AppResult<Market> {
    let _ = fetch_market_or_cry(pool, id).await?;
    if input.outcomes.is_empty() {
        return Err(AppError::BadRequest("нужен хотя бы один исход".into()));
    }

    let mut new_codes = std::collections::HashSet::new();
    if !input
        .outcomes
        .iter()
        .all(|code| new_codes.insert(code.as_str()))
    {
        return Err(AppError::BadRequest("исходы не должны повторяться".into()));
    }

    let mut tx = pool.begin().await?;

    let market = sqlx::query_as::<_, Market>(
        r#"UPDATE markets SET market_type = $2, period = $3, line = $4 WHERE id = $1
           RETURNING id, event_id, market_type, period, line"#,
    )
    .bind(id)
    .bind(&input.market_type)
    .bind(&input.period)
    .bind(input.line)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db_err) = e {
            if db_err.constraint().is_some() {
                return AppError::Conflict("рынок с такими параметрами уже есть".into());
            }
        }
        AppError::Database(e)
    })?;

    let existing: Vec<String> =
        sqlx::query_scalar("SELECT code FROM outcomes WHERE market_id = $1")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;

    for code in existing
        .iter()
        .filter(|code| !new_codes.contains(code.as_str()))
    {
        sqlx::query("DELETE FROM outcomes WHERE market_id = $1 AND code = $2")
            .bind(id)
            .bind(code)
            .execute(&mut *tx)
            .await?;
    }

    for code in &input.outcomes {
        if !existing.contains(code) {
            sqlx::query("INSERT INTO outcomes (id, market_id, code) VALUES ($1, $2, $3)")
                .bind(Uuid::new_v4())
                .bind(id)
                .bind(code)
                .execute(&mut *tx)
                .await
                .map_err(|e| {
                    if let sqlx::Error::Database(ref db_err) = e {
                        if db_err.constraint().is_some() {
                            return AppError::BadRequest(format!("некорректный исход '{}'", code));
                        }
                    }
                    AppError::Database(e)
                })?;
        }
    }

    tx.commit().await?;

    let mut market = market;
    market.outcomes = outcomes_for_market(pool, id).await?;
    Ok(market)
}

pub async fn yeet_market(pool: &PgPool, id: Uuid) -> AppResult<Market> {
    let row = fetch_market_or_cry(pool, id).await?;
    sqlx::query("DELETE FROM markets WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(row)
}

/// Исходы рынка.
pub async fn outcomes_for_market(pool: &PgPool, market_id: Uuid) -> AppResult<Vec<Outcome>> {
    let rows = sqlx::query_as::<_, Outcome>(
        "SELECT id, market_id, code FROM outcomes WHERE market_id = $1 ORDER BY code",
    )
    .bind(market_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

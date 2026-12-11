//! DAO для крючков (selectors). CRUD, фильтры по БК и статусу.

use crate::dto::SelectorInput;
use crate::error::{AppError, AppResult};
use crate::models::Selector;
use sqlx::PgPool;
use uuid::Uuid;

pub async fn all_hooks(
    pool: &PgPool,
    bookmaker_id: Option<Uuid>,
    status: Option<String>,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<Selector>> {
    let rows = sqlx::query_as::<_, Selector>(
        r#"SELECT id, created_at, validated_at, bookmaker_id, page_type, target_field,
                  kind, expression, status, generated_by
           FROM selectors
           WHERE ($1::uuid IS NULL OR bookmaker_id = $1)
             AND ($2::text IS NULL OR status = $2)
           ORDER BY created_at DESC
           LIMIT $3 OFFSET $4"#,
    )
    .bind(bookmaker_id)
    .bind(status)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn fetch_hook_or_cry(pool: &PgPool, id: Uuid) -> AppResult<Selector> {
    let row = sqlx::query_as::<_, Selector>(
        "SELECT id, created_at, validated_at, bookmaker_id, page_type, target_field, kind, expression, status, generated_by FROM selectors WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    row.ok_or_else(|| AppError::NotFound(format!("крючок {} не найден", id)))
}

pub async fn spawn_hook(pool: &PgPool, input: SelectorInput) -> AppResult<Selector> {
    let id = Uuid::new_v4();
    let row = sqlx::query_as::<_, Selector>(
        r#"INSERT INTO selectors (id, bookmaker_id, page_type, target_field, kind, expression, status, generated_by)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
           RETURNING id, created_at, validated_at, bookmaker_id, page_type, target_field, kind, expression, status, generated_by"#,
    )
    .bind(id)
    .bind(input.bookmaker_id)
    .bind(&input.page_type)
    .bind(&input.target_field)
    .bind(&input.kind)
    .bind(&input.expression)
    .bind(input.status.unwrap_or_else(|| "candidate".into()))
    .bind(&input.generated_by)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db_err) = e {
            if db_err.constraint().is_some() {
                return AppError::Conflict("нарушение уникальности или ссылочной целостности".into());
            }
        }
        AppError::Database(e)
    })?;
    Ok(row)
}

pub async fn patch_hook(pool: &PgPool, id: Uuid, input: SelectorInput) -> AppResult<Selector> {
    let _ = fetch_hook_or_cry(pool, id).await?;
    let row = sqlx::query_as::<_, Selector>(
        r#"UPDATE selectors
           SET bookmaker_id = $2, page_type = $3, target_field = $4, kind = $5,
               expression = $6, status = $7, generated_by = $8
           WHERE id = $1
           RETURNING id, created_at, validated_at, bookmaker_id, page_type, target_field, kind, expression, status, generated_by"#,
    )
    .bind(id)
    .bind(input.bookmaker_id)
    .bind(&input.page_type)
    .bind(&input.target_field)
    .bind(&input.kind)
    .bind(&input.expression)
    .bind(input.status.unwrap_or_else(|| "candidate".into()))
    .bind(&input.generated_by)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db_err) = e {
            if db_err.constraint().is_some() {
                return AppError::Conflict("нарушение уникальности или ссылочной целостности".into());
            }
        }
        AppError::Database(e)
    })?;
    Ok(row)
}

pub async fn yeet_hook(pool: &PgPool, id: Uuid) -> AppResult<Selector> {
    let row = fetch_hook_or_cry(pool, id).await?;
    sqlx::query("DELETE FROM selectors WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(row)
}

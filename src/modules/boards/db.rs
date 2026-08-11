use sqlx::PgPool;

use crate::id::Id;

use super::model::{Board, CreateBoard, UpdateBoard};

pub async fn create(pool: &PgPool, input: &CreateBoard) -> Result<Board, sqlx::Error> {
    sqlx::query_as::<_, Board>(
        "INSERT INTO boards (name) VALUES ($1) RETURNING id, name, created_at, updated_at",
    )
    .bind(&input.name)
    .fetch_one(pool)
    .await
}

pub async fn list(pool: &PgPool) -> Result<Vec<Board>, sqlx::Error> {
    sqlx::query_as::<_, Board>(
        "SELECT id, name, created_at, updated_at FROM boards ORDER BY created_at",
    )
    .fetch_all(pool)
    .await
}

pub async fn get(pool: &PgPool, id: Id) -> Result<Option<Board>, sqlx::Error> {
    sqlx::query_as::<_, Board>("SELECT id, name, created_at, updated_at FROM boards WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn update(
    pool: &PgPool,
    id: Id,
    input: &UpdateBoard,
) -> Result<Option<Board>, sqlx::Error> {
    sqlx::query_as::<_, Board>(
        "UPDATE boards SET name = $2, updated_at = NOW() WHERE id = $1 RETURNING id, name, created_at, updated_at",
    )
    .bind(id)
    .bind(input.name.as_ref().unwrap())
    .fetch_optional(pool)
    .await
}

pub async fn delete(pool: &PgPool, id: Id) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;

    sqlx::query(
        "DELETE FROM tasks WHERE column_id IN (SELECT id FROM columns WHERE board_id = $1)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM columns WHERE board_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    let result = sqlx::query("DELETE FROM boards WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(result.rows_affected() > 0)
}

use sqlx::PgPool;

use crate::id::Id;

use super::model::{Column, CreateColumn, UpdateColumn};

pub async fn board_exists(pool: &PgPool, board_id: Id) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM boards WHERE id = $1)")
        .bind(board_id)
        .fetch_one(pool)
        .await
}

pub async fn create(
    pool: &PgPool,
    board_id: Id,
    input: &CreateColumn,
) -> Result<Column, sqlx::Error> {
    sqlx::query_as::<_, Column>(
        "INSERT INTO columns (board_id, name, position) VALUES ($1, $2, $3) RETURNING id, board_id, name, position, created_at",
    )
    .bind(board_id)
    .bind(&input.name)
    .bind(input.position)
    .fetch_one(pool)
    .await
}

pub async fn list_by_board(pool: &PgPool, board_id: Id) -> Result<Vec<Column>, sqlx::Error> {
    sqlx::query_as::<_, Column>(
        "SELECT id, board_id, name, position, created_at FROM columns WHERE board_id = $1 ORDER BY position, created_at",
    )
    .bind(board_id)
    .fetch_all(pool)
    .await
}

pub async fn get(pool: &PgPool, id: Id) -> Result<Option<Column>, sqlx::Error> {
    sqlx::query_as::<_, Column>(
        "SELECT id, board_id, name, position, created_at FROM columns WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn exists(pool: &PgPool, id: Id) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM columns WHERE id = $1)")
        .bind(id)
        .fetch_one(pool)
        .await
}

pub async fn update(
    pool: &PgPool,
    id: Id,
    input: &UpdateColumn,
) -> Result<Option<Column>, sqlx::Error> {
    let existing = get(pool, id).await?;
    let Some(existing) = existing else {
        return Ok(None);
    };

    let name = input.name.as_ref().unwrap_or(&existing.name);
    let position = input.position.unwrap_or(existing.position);

    sqlx::query_as::<_, Column>(
        "UPDATE columns SET name = $2, position = $3 WHERE id = $1 RETURNING id, board_id, name, position, created_at",
    )
    .bind(id)
    .bind(name)
    .bind(position)
    .fetch_optional(pool)
    .await
}

pub async fn delete(pool: &PgPool, id: Id) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;

    sqlx::query("DELETE FROM tasks WHERE column_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    let result = sqlx::query("DELETE FROM columns WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(result.rows_affected() > 0)
}

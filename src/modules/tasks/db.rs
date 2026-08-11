use sqlx::PgPool;

use crate::id::Id;

use super::model::{CreateTask, Task, UpdateTask};

pub async fn column_exists(pool: &PgPool, column_id: Id) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM columns WHERE id = $1)")
        .bind(column_id)
        .fetch_one(pool)
        .await
}

pub async fn create(pool: &PgPool, column_id: Id, input: &CreateTask) -> Result<Task, sqlx::Error> {
    sqlx::query_as::<_, Task>(
        "INSERT INTO tasks (column_id, title, description, position) VALUES ($1, $2, $3, $4) RETURNING id, column_id, title, description, position, created_at, updated_at",
    )
    .bind(column_id)
    .bind(&input.title)
    .bind(&input.description)
    .bind(input.position)
    .fetch_one(pool)
    .await
}

pub async fn list_by_column(pool: &PgPool, column_id: Id) -> Result<Vec<Task>, sqlx::Error> {
    sqlx::query_as::<_, Task>(
        "SELECT id, column_id, title, description, position, created_at, updated_at FROM tasks WHERE column_id = $1 ORDER BY position, created_at",
    )
    .bind(column_id)
    .fetch_all(pool)
    .await
}

pub async fn get(pool: &PgPool, id: Id) -> Result<Option<Task>, sqlx::Error> {
    sqlx::query_as::<_, Task>(
        "SELECT id, column_id, title, description, position, created_at, updated_at FROM tasks WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn update(
    pool: &PgPool,
    id: Id,
    input: &UpdateTask,
) -> Result<Option<Task>, sqlx::Error> {
    let existing = get(pool, id).await?;
    let Some(existing) = existing else {
        return Ok(None);
    };

    let column_id = input.column_id.unwrap_or(existing.column_id);
    let title = input.title.as_ref().unwrap_or(&existing.title);
    let description = input.description.as_ref().unwrap_or(&existing.description);
    let position = input.position.unwrap_or(existing.position);

    sqlx::query_as::<_, Task>(
        "UPDATE tasks SET column_id = $2, title = $3, description = $4, position = $5, updated_at = NOW() WHERE id = $1 RETURNING id, column_id, title, description, position, created_at, updated_at",
    )
    .bind(id)
    .bind(column_id)
    .bind(title)
    .bind(description)
    .bind(position)
    .fetch_optional(pool)
    .await
}

pub async fn delete(pool: &PgPool, id: Id) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM tasks WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

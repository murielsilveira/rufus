use axum::{Json, extract::State, http::StatusCode};
use sqlx::PgPool;

use crate::error::{AppError, AppJson};
use crate::id::Id;

use super::db;
use super::model::{CreateTask, Task, UpdateTask};

pub async fn create(
    State(pool): State<PgPool>,
    column_id: Id,
    AppJson(input): AppJson<CreateTask>,
) -> Result<(StatusCode, Json<Task>), AppError> {
    if input.title.trim().is_empty() {
        return Err(AppError::bad_request());
    }

    if !db::column_exists(&pool, column_id).await? {
        return Err(AppError::not_found());
    }

    let task = db::create(&pool, column_id, &input).await?;
    Ok((StatusCode::CREATED, Json(task)))
}

pub async fn list(State(pool): State<PgPool>, column_id: Id) -> Result<Json<Vec<Task>>, AppError> {
    if !db::column_exists(&pool, column_id).await? {
        return Err(AppError::not_found());
    }

    let tasks = db::list_by_column(&pool, column_id).await?;
    Ok(Json(tasks))
}

pub async fn get(State(pool): State<PgPool>, id: Id) -> Result<Json<Task>, AppError> {
    let task = db::get(&pool, id).await?.ok_or(AppError::not_found())?;
    Ok(Json(task))
}

pub async fn update(
    State(pool): State<PgPool>,
    id: Id,
    AppJson(input): AppJson<UpdateTask>,
) -> Result<Json<Task>, AppError> {
    if input.is_empty() {
        return Err(AppError::bad_request());
    }

    if let Some(title) = &input.title
        && title.trim().is_empty()
    {
        return Err(AppError::bad_request());
    }

    if let Some(column_id) = input.column_id
        && !db::column_exists(&pool, column_id).await?
    {
        return Err(AppError::not_found());
    }

    let task = db::get(&pool, id).await?.ok_or(AppError::not_found())?;

    let task = db::update(&pool, id, &input).await?.unwrap_or(task);
    Ok(Json(task))
}

pub async fn delete(State(pool): State<PgPool>, id: Id) -> Result<StatusCode, AppError> {
    let deleted = db::delete(&pool, id).await?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::not_found())
    }
}

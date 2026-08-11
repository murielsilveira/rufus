use axum::{Json, extract::State, http::StatusCode};
use sqlx::PgPool;

use crate::error::{AppError, AppJson};
use crate::id::Id;

use super::db;
use super::model::{Board, CreateBoard, UpdateBoard};

pub async fn create(
    State(pool): State<PgPool>,
    AppJson(input): AppJson<CreateBoard>,
) -> Result<(StatusCode, Json<Board>), AppError> {
    if input.name.trim().is_empty() {
        return Err(AppError::bad_request());
    }

    let board = db::create(&pool, &input).await?;
    Ok((StatusCode::CREATED, Json(board)))
}

pub async fn list(State(pool): State<PgPool>) -> Result<Json<Vec<Board>>, AppError> {
    let boards = db::list(&pool).await?;
    Ok(Json(boards))
}

pub async fn get(State(pool): State<PgPool>, id: Id) -> Result<Json<Board>, AppError> {
    let board = db::get(&pool, id).await?.ok_or(AppError::not_found())?;
    Ok(Json(board))
}

pub async fn update(
    State(pool): State<PgPool>,
    id: Id,
    AppJson(input): AppJson<UpdateBoard>,
) -> Result<Json<Board>, AppError> {
    if input.is_empty() {
        return Err(AppError::bad_request());
    }

    if let Some(name) = &input.name
        && name.trim().is_empty()
    {
        return Err(AppError::bad_request());
    }

    let board = db::update(&pool, id, &input)
        .await?
        .ok_or(AppError::not_found())?;
    Ok(Json(board))
}

pub async fn delete(State(pool): State<PgPool>, id: Id) -> Result<StatusCode, AppError> {
    let deleted = db::delete(&pool, id).await?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::not_found())
    }
}

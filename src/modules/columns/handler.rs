use axum::{Json, extract::State, http::StatusCode};
use sqlx::PgPool;

use crate::error::{AppError, AppJson};
use crate::id::Id;

use super::db;
use super::model::{Column, CreateColumn, UpdateColumn};

pub async fn create(
    State(pool): State<PgPool>,
    board_id: Id,
    AppJson(input): AppJson<CreateColumn>,
) -> Result<(StatusCode, Json<Column>), AppError> {
    if input.name.trim().is_empty() {
        return Err(AppError::bad_request());
    }

    if !db::board_exists(&pool, board_id).await? {
        return Err(AppError::not_found());
    }

    let column = db::create(&pool, board_id, &input).await?;
    Ok((StatusCode::CREATED, Json(column)))
}

pub async fn list(State(pool): State<PgPool>, board_id: Id) -> Result<Json<Vec<Column>>, AppError> {
    if !db::board_exists(&pool, board_id).await? {
        return Err(AppError::not_found());
    }

    let columns = db::list_by_board(&pool, board_id).await?;
    Ok(Json(columns))
}

pub async fn get(State(pool): State<PgPool>, id: Id) -> Result<Json<Column>, AppError> {
    let column = db::get(&pool, id).await?.ok_or(AppError::not_found())?;
    Ok(Json(column))
}

pub async fn update(
    State(pool): State<PgPool>,
    id: Id,
    AppJson(input): AppJson<UpdateColumn>,
) -> Result<Json<Column>, AppError> {
    if input.is_empty() {
        return Err(AppError::bad_request());
    }

    if let Some(name) = &input.name
        && name.trim().is_empty()
    {
        return Err(AppError::bad_request());
    }

    let column = db::update(&pool, id, &input)
        .await?
        .ok_or(AppError::not_found())?;
    Ok(Json(column))
}

pub async fn delete(State(pool): State<PgPool>, id: Id) -> Result<StatusCode, AppError> {
    let deleted = db::delete(&pool, id).await?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::not_found())
    }
}

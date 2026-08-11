use axum::Router;
use axum::routing::{delete, get, patch, post};
use sqlx::PgPool;

use crate::modules::{boards, columns, tasks};

#[rustfmt::skip]
pub fn router() -> Router<PgPool> {
    Router::new()
        .route("/api/v1/boards", post(boards::handler::create))
        .route("/api/v1/boards", get(boards::handler::list))
        .route("/api/v1/boards/{id}", get(boards::handler::get))
        .route("/api/v1/boards/{id}", patch(boards::handler::update))
        .route("/api/v1/boards/{id}", delete(boards::handler::delete))
        .route("/api/v1/boards/{board_id}/columns", post(columns::handler::create))
        .route("/api/v1/boards/{board_id}/columns", get(columns::handler::list))
        .route("/api/v1/columns/{id}", get(columns::handler::get))
        .route("/api/v1/columns/{id}", patch(columns::handler::update))
        .route("/api/v1/columns/{id}", delete(columns::handler::delete))
        .route("/api/v1/columns/{column_id}/tasks", post(tasks::handler::create))
        .route("/api/v1/columns/{column_id}/tasks", get(tasks::handler::list))
        .route("/api/v1/tasks/{id}", get(tasks::handler::get))
        .route("/api/v1/tasks/{id}", patch(tasks::handler::update))
        .route("/api/v1/tasks/{id}", delete(tasks::handler::delete))
}

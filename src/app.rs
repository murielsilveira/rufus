use axum::Router;
use sqlx::PgPool;
use tower_http::trace::TraceLayer;

use crate::routes;

pub fn create_app(pool: PgPool) -> Router {
    routes::router()
        .layer(TraceLayer::new_for_http())
        .with_state(pool)
}

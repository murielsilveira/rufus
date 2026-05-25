use std::time::Instant;

use axum::Router;
use axum::extract::Request;
use axum::middleware::{self, Next};
use axum::response::Response;
use sqlx::PgPool;

use crate::{routes};

pub fn create_app(pool: PgPool) -> Router {
    routes::router()
        .layer(middleware::from_fn(log_request))
        .with_state(pool)
}

async fn log_request(request: Request, next: Next) -> Response {
    let method = request.method().as_str().to_owned();
    let path = request.uri().path().to_owned();
    let start = Instant::now();

    let response = next.run(request).await;
    let elapsed = start.elapsed();

    tracing::info!(
        target: "rufus::http",
        method = %method,
        path = %path,
        status = response.status().as_u16(),
        elapsed_secs = elapsed.as_secs_f64(),
    );

    response
}

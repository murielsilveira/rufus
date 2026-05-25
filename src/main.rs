use rufus::{config::Config, create_app, db};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let config = Config::from_env().expect("failed to load config");
    let pool = db::connect(&config.database_url)
        .await
        .expect("failed to connect to database");

    let app = create_app(pool);
    let addr = format!("0.0.0.0:{}", config.port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind");

    tracing::info!("listening on {addr}");
    axum::serve(listener, app).await.expect("server error");
}

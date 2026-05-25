use rufus::{config::Config, db};

#[tokio::main]
async fn main() {
    let config = Config::from_env().expect("failed to load config");
    let pool = db::connect(&config.database_url)
        .await
        .expect("failed to connect to database");
    db::migrate(&pool).await.expect("failed to run migrations");
    println!("migrations applied");
}

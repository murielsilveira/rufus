use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, PgPool};

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

pub async fn connect(database_url: &str) -> Result<PgPool, sqlx::Error> {
    let options = database_url
        .parse::<PgConnectOptions>()?
        .log_statements(tracing::log::LevelFilter::Trace);

    PgPoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await
}

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    MIGRATOR.run(pool).await
}

pub async fn revert(pool: &PgPool, steps: u32) -> Result<(), sqlx::migrate::MigrateError> {
    let current = current_version(pool).await?;
    if current == 0 {
        return Ok(());
    }

    let steps = steps.min(current as u32);
    let target = current - steps as i64;
    MIGRATOR.undo(pool, target).await
}

async fn current_version(pool: &PgPool) -> Result<i64, sqlx::migrate::MigrateError> {
    let table_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1
            FROM information_schema.tables
            WHERE table_schema = 'public' AND table_name = '_sqlx_migrations'
        )",
    )
    .fetch_one(pool)
    .await
    .map_err(|e| sqlx::migrate::MigrateError::Execute(e.into()))?;

    if !table_exists {
        return Ok(0);
    }

    sqlx::query_scalar(
        "SELECT COALESCE(MAX(version), 0)::bigint FROM _sqlx_migrations WHERE success = true",
    )
    .fetch_one(pool)
    .await
    .map_err(|e| sqlx::migrate::MigrateError::Execute(e.into()))
}

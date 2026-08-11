use rufus::{config::Config, db};

#[tokio::main]
async fn main() {
    let config = Config::from_env().expect("failed to load config");
    let pool = db::connect(&config.database_url)
        .await
        .expect("failed to connect to database");

    match std::env::args().nth(1).as_deref() {
        None | Some("up") => {
            db::migrate(&pool).await.expect("failed to run migrations");
            println!("migrations applied");
        }
        Some("down") => {
            let steps = std::env::args()
                .nth(2)
                .map(|value| value.parse().expect("steps must be a number"))
                .unwrap_or(1);
            db::revert(&pool, steps)
                .await
                .expect("failed to revert migrations");
            println!("reverted {steps} migration(s)");
        }
        Some(command) => {
            eprintln!("unknown command: {command}");
            eprintln!("usage: migrate [up|down [steps]]");
            std::process::exit(1);
        }
    }
}

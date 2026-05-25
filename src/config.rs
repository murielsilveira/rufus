pub struct Config {
    pub port: u16,
    pub database_url: String,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        dotenvy::dotenv().ok();

        let port = match std::env::var("PORT") {
            Ok(value) => value.parse().map_err(|_| "invalid PORT".to_string())?,
            Err(_) => 7000,
        };

        let database_url =
            std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL must be set".to_string())?;

        Ok(Self { port, database_url })
    }
}

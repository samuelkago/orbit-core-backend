use anyhow::{Context, Result};
use learnquest::db;

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    let database_url = std::env::var("DATABASE_URL").context("DATABASE_URL must be set")?;
    let max_connections = std::env::var("DB_MAX_CONNECTIONS").ok().and_then(|value| value.parse().ok()).unwrap_or(5);

    let pool = db::connect(&database_url, max_connections).await?;
    db::migrate(&pool).await?;
    println!("database migrations applied successfully");
    Ok(())
}

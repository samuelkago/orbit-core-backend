//! Database bootstrap: connection pool + embedded migrations.

use std::time::Duration;

use anyhow::{Context, Result};
use sqlx::{postgres::PgPoolOptions, PgPool};

pub async fn connect(database_url: &str, max_connections: u32) -> Result<PgPool> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(database_url)
        .await
        .context("could not connect to PostgreSQL (is DATABASE_URL correct and the DB running?)")
}

/// Migrations are embedded in the binary at compile time from ./migrations.
pub async fn migrate(pool: &PgPool) -> Result<()> {
    // Migrations are embedded at compile time so deployments do not require sqlx-cli.
    sqlx::migrate!("./migrations").run(pool).await.context("failed to run database migrations")
}

//! Binary entry point for the Clean Architecture CRUD API.
//!
//! Loads `.env` (when present), initializes tracing and runs the server with
//! configuration from environment variables.

use anyhow::Context;
use example_api::{AppConfig, run};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = AppConfig::from_env().context("failed to load configuration")?;
    run(config).await
}

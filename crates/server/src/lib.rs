//! Composition root for the Clean Architecture CRUD API.
//!
//! This is the only crate that knows every concrete type: it loads
//! configuration, builds the SQLite or PostgreSQL adapter selected by the
//! `DATABASE_URL` scheme (features `sqlite` and `postgres`, default `sqlite`)
//! and system clock, injects them into the application service and hands the
//! resulting state to the HTTP router. Integration tests reuse [`build_app`]
//! to exercise the full stack without opening a real network port.
//!
//! * [`AppConfig`] — environment-based configuration.
//! * [`build_state`] — database initialization and dependency wiring.
//! * [`build_app`] — constructs the Axum router for a configuration.
//! * [`run`] — binds a TCP listener and serves with graceful shutdown.

#![forbid(unsafe_code)]

pub mod config;

#[cfg(any(feature = "sqlite", feature = "postgres"))]
use std::sync::Arc;

use anyhow::Context;
use example_api_application::TodoService;
use example_api_http::{AppState, router};
#[cfg(any(feature = "sqlite", feature = "postgres"))]
use example_api_infrastructure::SystemClock;

pub use config::AppConfig;

/// Initializes the database, applies migrations and wires all adapters into
/// [`AppState`].
///
/// A `postgres://` or `postgresql://` `DATABASE_URL` selects the PostgreSQL
/// adapter (requires the `postgres` feature); any other URL uses SQLite
/// (requires the `sqlite` feature, enabled by default).
///
/// # Errors
///
/// Returns an error when the selected database cannot be opened or migrated,
/// or when the URL requires a feature that was not compiled in.
pub async fn build_state(config: &AppConfig) -> anyhow::Result<AppState> {
    let service = if is_postgres_url(&config.database_url) {
        build_postgres_service(config).await?
    } else {
        build_sqlite_service(config).await?
    };
    Ok(AppState::new(service))
}

fn is_postgres_url(database_url: &str) -> bool {
    database_url
        .trim()
        .split_once("://")
        .is_some_and(|(scheme, _)| {
            scheme.eq_ignore_ascii_case("postgres") || scheme.eq_ignore_ascii_case("postgresql")
        })
}

#[cfg(feature = "postgres")]
async fn build_postgres_service(config: &AppConfig) -> anyhow::Result<TodoService> {
    let repository =
        example_api_infrastructure::PostgresTodoRepository::connect(&config.database_url)
            .await
            .context("failed to initialize PostgreSQL repository")?;
    Ok(TodoService::new(
        Arc::new(repository),
        Arc::new(SystemClock),
    ))
}

#[cfg(not(feature = "postgres"))]
async fn build_postgres_service(_config: &AppConfig) -> anyhow::Result<TodoService> {
    anyhow::bail!(
        "DATABASE_URL points to PostgreSQL, but this binary was built without the `postgres` feature"
    )
}

#[cfg(feature = "sqlite")]
async fn build_sqlite_service(config: &AppConfig) -> anyhow::Result<TodoService> {
    let repository =
        example_api_infrastructure::SqliteTodoRepository::connect(&config.database_url)
            .await
            .context("failed to initialize SQLite repository")?;
    Ok(TodoService::new(
        Arc::new(repository),
        Arc::new(SystemClock),
    ))
}

#[cfg(not(feature = "sqlite"))]
async fn build_sqlite_service(_config: &AppConfig) -> anyhow::Result<TodoService> {
    anyhow::bail!(
        "DATABASE_URL points to SQLite, but this binary was built without the `sqlite` feature"
    )
}

/// Builds the complete HTTP application (router + middleware + OpenAPI) for
/// the given configuration.
///
/// # Errors
///
/// Returns an error when the database cannot be opened or migrated.
pub async fn build_app(config: &AppConfig) -> anyhow::Result<axum::Router> {
    let state = build_state(config).await?;
    Ok(router(state))
}

/// Runs the HTTP server until `Ctrl-C` or `SIGTERM`.
///
/// # Errors
///
/// Returns an error when startup fails (database, bind address) or the server
/// stops unexpectedly.
pub async fn run(config: AppConfig) -> anyhow::Result<()> {
    let app = build_app(&config).await?;
    let listener = tokio::net::TcpListener::bind(config.bind_addr)
        .await
        .with_context(|| format!("failed to bind {}", config.bind_addr))?;
    tracing::info!(addr = %config.bind_addr, "HTTP server listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("HTTP server failed")
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "failed to install Ctrl-C handler");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "failed to install SIGTERM handler");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutdown signal received");
}

#[cfg(test)]
mod tests {
    use super::is_postgres_url;

    #[test]
    fn recognises_postgres_url_schemes() {
        assert!(is_postgres_url("postgres://user:pass@localhost/db"));
        assert!(is_postgres_url("  postgresql://localhost/db  "));
        assert!(is_postgres_url("POSTGRES://localhost/db"));
        assert!(!is_postgres_url("sqlite://data.db"));
        assert!(!is_postgres_url("sqlite::memory:"));
        assert!(!is_postgres_url(""));
    }
}

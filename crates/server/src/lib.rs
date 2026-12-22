//! Composition root for the Clean Architecture CRUD API.
//!
//! This is the only crate that knows every concrete type: it loads
//! configuration, builds the SQLite adapter and system clock, injects them
//! into the application service and hands the resulting state to the HTTP
//! router. Integration tests reuse [`build_app`] to exercise the full stack
//! without opening a real network port.
//!
//! * [`AppConfig`] — environment-based configuration.
//! * [`build_state`] — database initialization and dependency wiring.
//! * [`build_app`] — constructs the Axum router for a configuration.
//! * [`run`] — binds a TCP listener and serves with graceful shutdown.

#![forbid(unsafe_code)]

pub mod config;

use std::sync::Arc;

use anyhow::Context;
use example_api_application::TodoService;
use example_api_http::{AppState, router};
use example_api_infrastructure::{SqliteTodoRepository, SystemClock};

pub use config::AppConfig;

/// Initializes the database, applies migrations and wires all adapters into
/// [`AppState`].
///
/// # Errors
///
/// Returns an error when the SQLite database cannot be opened or migrated.
pub async fn build_state(config: &AppConfig) -> anyhow::Result<AppState> {
    let repository = SqliteTodoRepository::connect(&config.database_url)
        .await
        .context("failed to initialize SQLite repository")?;
    let service = TodoService::new(Arc::new(repository), Arc::new(SystemClock));
    Ok(AppState::new(service))
}

/// Builds the complete HTTP application (router + middleware + OpenAPI) for
/// the given configuration.
///
/// # Errors
///
/// Returns an error when the SQLite database cannot be opened or migrated.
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

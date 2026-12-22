//! Environment-driven runtime configuration.

use std::net::SocketAddr;

use anyhow::{Context, Result};

/// Default listen address used when `BIND_ADDR` is not set.
pub const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8080";
/// Default SQLite URL used when `DATABASE_URL` is not set.
pub const DEFAULT_DATABASE_URL: &str = "sqlite://data.db";

/// Runtime configuration loaded from environment variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    /// Address the HTTP server binds to (`BIND_ADDR`).
    pub bind_addr: SocketAddr,
    /// SQLite connection URL (`DATABASE_URL`).
    pub database_url: String,
}

impl AppConfig {
    /// Creates a configuration from explicit values.
    #[must_use]
    pub fn new(bind_addr: SocketAddr, database_url: impl Into<String>) -> Self {
        Self {
            bind_addr,
            database_url: database_url.into(),
        }
    }

    /// Loads configuration from the process environment.
    ///
    /// # Errors
    ///
    /// Returns an error when `BIND_ADDR` is not a valid socket address.
    pub fn from_env() -> Result<Self> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let raw_bind_addr = lookup("BIND_ADDR").unwrap_or_else(|| DEFAULT_BIND_ADDR.to_owned());
        let bind_addr: SocketAddr = raw_bind_addr
            .parse()
            .with_context(|| format!("invalid BIND_ADDR: {raw_bind_addr}"))?;
        let database_url =
            lookup("DATABASE_URL").unwrap_or_else(|| DEFAULT_DATABASE_URL.to_owned());
        let database_url = database_url.trim().to_owned();
        if database_url.is_empty() {
            anyhow::bail!("DATABASE_URL must not be empty");
        }
        Ok(Self {
            bind_addr,
            database_url,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn defaults_apply_when_variables_are_absent() {
        let config = AppConfig::from_lookup(lookup(&[])).expect("defaults are valid");
        assert_eq!(config.bind_addr.to_string(), DEFAULT_BIND_ADDR);
        assert_eq!(config.database_url, DEFAULT_DATABASE_URL);
    }

    #[test]
    fn environment_values_override_defaults() {
        let config = AppConfig::from_lookup(lookup(&[
            ("BIND_ADDR", "0.0.0.0:9000"),
            ("DATABASE_URL", " sqlite://custom.db "),
        ]))
        .expect("explicit values are valid");
        assert_eq!(config.bind_addr.to_string(), "0.0.0.0:9000");
        assert_eq!(config.database_url, "sqlite://custom.db");
    }

    #[test]
    fn invalid_bind_address_is_rejected() {
        let error = AppConfig::from_lookup(lookup(&[("BIND_ADDR", "not-an-address")]))
            .expect_err("invalid socket address must fail");
        assert!(
            error.to_string().contains("invalid BIND_ADDR"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn empty_database_url_is_rejected() {
        let error = AppConfig::from_lookup(lookup(&[("DATABASE_URL", "   ")]))
            .expect_err("blank database url must fail");
        assert!(
            error.to_string().contains("DATABASE_URL must not be empty"),
            "unexpected error: {error}"
        );
    }
}

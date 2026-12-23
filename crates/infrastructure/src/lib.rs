//! Infrastructure layer: outbound adapters for domain ports.
//!
//! This crate depends on [`example_api_domain`] (port definitions) and on
//! concrete libraries such as `sqlx`. Nothing here knows about HTTP or the
//! application layer.
//!
//! Features (at least one store is enabled by default):
//!
//! * `sqlite` (default) — `SqliteTodoRepository` implements
//!   [`example_api_domain::TodoRepository`] on `SQLite`, with migrations from
//!   `crates/infrastructure/migrations`.
//! * `postgres` — `PostgresTodoRepository` implements the same port on
//!   `PostgreSQL`, with migrations from `crates/infrastructure/migrations_postgres`.
//! * [`SystemClock`] implements [`example_api_domain::Clock`] using the operating system clock.

#![forbid(unsafe_code)]

#[cfg(feature = "postgres")]
pub mod postgres;
#[cfg(feature = "sqlite")]
pub mod sqlite;
pub mod system_clock;

#[cfg(feature = "postgres")]
pub use postgres::PostgresTodoRepository;
#[cfg(feature = "sqlite")]
pub use sqlite::SqliteTodoRepository;
pub use system_clock::SystemClock;

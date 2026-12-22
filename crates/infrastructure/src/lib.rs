//! Infrastructure layer: outbound adapters implementing domain ports.
//!
//! This crate depends on [`example_api_domain`] (port definitions) and on concrete
//! libraries such as `sqlx`. Nothing here knows about HTTP or the application
//! layer.
//!
//! * [`SqliteTodoRepository`] implements [`example_api_domain::TodoRepository`] on `SQLite`.
//! * [`SystemClock`] implements [`example_api_domain::Clock`] using the operating system clock.

#![forbid(unsafe_code)]

pub mod sqlite;
pub mod system_clock;

pub use sqlite::SqliteTodoRepository;
pub use system_clock::SystemClock;

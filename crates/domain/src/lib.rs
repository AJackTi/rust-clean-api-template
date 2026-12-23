//! Pure domain layer: entities, value objects, domain errors and ports.
//!
//! This crate has no dependency on HTTP frameworks, databases, serialization
//! frameworks or logging. Everything here is owned by the business and can be
//! unit-tested in isolation.
//!
//! * [`mod@todo`] — the [`Todo`] aggregate and its validated value objects.
//! * [`repository`] — the outbound [`TodoRepository`] port and pagination types.
//! * [`clock`] — the [`Clock`] time port.
//! * [`error`] — [`DomainError`], raised when an invariant is violated.
//!
//! The dependency rule of the architecture starts here: outer layers depend on
//! this crate; this crate depends on nobody in the workspace.

#![forbid(unsafe_code)]

pub mod clock;
pub mod error;
pub mod repository;
pub mod todo;

pub use clock::Clock;
pub use error::DomainError;
pub use repository::{ListTodosQuery, RepositoryError, TodoPage, TodoRepository, WriteOutcome};
pub use todo::{
    DescriptionChange, INITIAL_VERSION, Todo, TodoChanges, TodoDescription, TodoId, TodoTitle,
};

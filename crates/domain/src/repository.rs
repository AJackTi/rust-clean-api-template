//! Outbound persistence port.
//!
//! The domain defines *what* it needs from storage; adapters in the
//! `infrastructure` crate implement the trait with a concrete database.

use async_trait::async_trait;
use thiserror::Error;

use crate::todo::{Todo, TodoId};

/// Filter and pagination parameters for listing todos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListTodosQuery {
    /// Maximum number of items to return.
    pub limit: u32,
    /// Number of items to skip from the start of the filtered result.
    pub offset: u32,
    /// When set, only todos with this completion flag are returned.
    pub completed: Option<bool>,
}

/// A page of todos together with the total count matching the filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoPage {
    /// Items in this page.
    pub items: Vec<Todo>,
    /// Total number of todos matching the filter, ignoring pagination.
    pub total: u64,
}

/// Outcome of a version-guarded repository write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WriteOutcome {
    /// The write applied to the expected version.
    Applied,
    /// No row exists for the identifier.
    NotFound,
    /// The stored row exists but its version differs from the expected one.
    VersionConflict,
}

/// Errors returned by a [`TodoRepository`] adapter.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum RepositoryError {
    /// The underlying datastore failed or returned invalid data.
    #[error("repository failure: {0}")]
    Unexpected(String),
}

/// Persistence port for [`Todo`] aggregates.
///
/// Implementations live in the infrastructure layer (for example the `SQLite`
/// adapter). Use cases only depend on this trait, which keeps the domain
/// testable with an in-memory fake and allows swapping the database without
/// touching the application layer.
#[async_trait]
pub trait TodoRepository: Send + Sync {
    /// Inserts a new todo.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the datastore write fails.
    async fn insert(&self, todo: &Todo) -> Result<(), RepositoryError>;

    /// Finds a todo by id, returning `None` when it does not exist.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the datastore query fails.
    async fn find_by_id(&self, id: TodoId) -> Result<Option<Todo>, RepositoryError>;

    /// Lists todos matching the filter, ordered newest first.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the datastore query fails.
    async fn list(&self, query: ListTodosQuery) -> Result<TodoPage, RepositoryError>;

    /// Replaces an existing todo when its stored version equals `expected_version`.
    ///
    /// On success the persisted row holds the fields and `version` of `todo`.
    /// The write is rejected with [`WriteOutcome::VersionConflict`] when the
    /// row exists but another writer already changed its version.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the datastore write fails.
    async fn update(
        &self,
        todo: &Todo,
        expected_version: u64,
    ) -> Result<WriteOutcome, RepositoryError>;

    /// Deletes a todo when its stored version equals `expected_version`.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the datastore write fails.
    async fn delete(
        &self,
        id: TodoId,
        expected_version: u64,
    ) -> Result<WriteOutcome, RepositoryError>;

    /// Checks that the datastore is reachable (used by readiness probes).
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the datastore cannot be reached.
    async fn ping(&self) -> Result<(), RepositoryError>;
}

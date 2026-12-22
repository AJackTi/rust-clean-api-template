//! Application errors returned by use cases.

use example_api_domain::{DomainError, RepositoryError};
use thiserror::Error;

/// Errors returned by application use cases.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ApplicationError {
    /// The input violates a domain invariant.
    #[error(transparent)]
    Validation(#[from] DomainError),
    /// The requested todo does not exist.
    #[error("todo not found")]
    NotFound,
    /// The persistence port failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

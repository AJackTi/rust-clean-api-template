//! Domain invariant errors.

use thiserror::Error;

/// Errors raised when a domain invariant is violated.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum DomainError {
    /// The todo title was empty after trimming whitespace.
    #[error("title must not be empty")]
    EmptyTitle,
    /// The todo title exceeds [`crate::todo::MAX_TITLE_LEN`] characters.
    #[error("title must be at most {max} characters")]
    TitleTooLong {
        /// Maximum number of characters allowed in a title.
        max: usize,
    },
    /// A todo description was empty after trimming whitespace.
    #[error("description must not be empty when provided")]
    EmptyDescription,
    /// The todo description exceeds [`crate::todo::MAX_DESCRIPTION_LEN`] characters.
    #[error("description must be at most {max} characters")]
    DescriptionTooLong {
        /// Maximum number of characters allowed in a description.
        max: usize,
    },
    /// The provided value is not a valid todo identifier.
    #[error("invalid todo id")]
    InvalidId,
}

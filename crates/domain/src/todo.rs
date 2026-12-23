//! The `Todo` aggregate and its validated value objects.
//!
//! Invariants are enforced at construction time: a [`TodoTitle`] is never empty
//! and never longer than [`MAX_TITLE_LEN`] characters, a [`TodoDescription`] is
//! never empty and never longer than [`MAX_DESCRIPTION_LEN`] characters.

use std::fmt;
use std::str::FromStr;

use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::DomainError;

/// Maximum number of characters allowed in a todo title.
pub const MAX_TITLE_LEN: usize = 120;
/// Maximum number of characters allowed in a todo description.
pub const MAX_DESCRIPTION_LEN: usize = 1000;
/// Version assigned to a newly created todo.
pub const INITIAL_VERSION: u64 = 1;

/// Strongly-typed todo identifier backed by a UUID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TodoId(Uuid);

impl TodoId {
    /// Generates a new random identifier.
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    /// Wraps an existing UUID.
    #[must_use]
    pub fn from_uuid(value: Uuid) -> Self {
        Self(value)
    }

    /// Returns the inner UUID.
    #[must_use]
    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl Default for TodoId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for TodoId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl FromStr for TodoId {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(value)
            .map(Self)
            .map_err(|_| DomainError::InvalidId)
    }
}

impl From<TodoId> for Uuid {
    fn from(value: TodoId) -> Self {
        value.0
    }
}

/// A validated, trimmed todo title.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TodoTitle(String);

impl TodoTitle {
    /// Validates and trims a raw title.
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::EmptyTitle`] if the trimmed title is empty, or
    /// [`DomainError::TitleTooLong`] if it exceeds [`MAX_TITLE_LEN`] characters.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(DomainError::EmptyTitle);
        }
        if trimmed.chars().count() > MAX_TITLE_LEN {
            return Err(DomainError::TitleTooLong { max: MAX_TITLE_LEN });
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// Returns the validated title text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TodoTitle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for TodoTitle {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}

/// A validated, trimmed todo description.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TodoDescription(String);

impl TodoDescription {
    /// Validates and trims a raw description.
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::EmptyDescription`] if the trimmed description is
    /// empty, or [`DomainError::DescriptionTooLong`] if it exceeds
    /// [`MAX_DESCRIPTION_LEN`] characters.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(DomainError::EmptyDescription);
        }
        if trimmed.chars().count() > MAX_DESCRIPTION_LEN {
            return Err(DomainError::DescriptionTooLong {
                max: MAX_DESCRIPTION_LEN,
            });
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// Returns the validated description text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TodoDescription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for TodoDescription {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}

/// How an update changes the optional description of a [`Todo`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum DescriptionChange {
    /// Leave the current description unchanged.
    #[default]
    Keep,
    /// Remove the current description.
    Clear,
    /// Replace the description with a validated value.
    Set(TodoDescription),
}

/// Partial update applied to a [`Todo`]; `None` fields are left unchanged.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TodoChanges {
    /// New title, when the update changes it.
    pub title: Option<TodoTitle>,
    /// How the update changes the description.
    pub description: DescriptionChange,
    /// New completion flag, when the update changes it.
    pub completed: Option<bool>,
}

/// The `Todo` aggregate root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Todo {
    id: TodoId,
    title: TodoTitle,
    description: Option<TodoDescription>,
    completed: bool,
    version: u64,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl Todo {
    /// Creates a new, not-completed todo with a fresh identifier.
    #[must_use]
    pub fn new(
        title: TodoTitle,
        description: Option<TodoDescription>,
        now: OffsetDateTime,
    ) -> Self {
        Self::reconstitute(
            TodoId::new(),
            title,
            description,
            false,
            INITIAL_VERSION,
            now,
            now,
        )
    }

    /// Rebuilds a todo from persisted state without generating a new id.
    ///
    /// Value objects are still validated because they are passed as
    /// [`TodoTitle`] / [`TodoDescription`] instances.
    #[must_use]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "reconstitution mirrors a persisted row, whose completion is a boolean column"
    )]
    pub fn reconstitute(
        id: TodoId,
        title: TodoTitle,
        description: Option<TodoDescription>,
        completed: bool,
        version: u64,
        created_at: OffsetDateTime,
        updated_at: OffsetDateTime,
    ) -> Self {
        Self {
            id,
            title,
            description,
            completed,
            version,
            created_at,
            updated_at,
        }
    }

    /// Applies a partial update, bumps `updated_at` and increments the version.
    ///
    /// # Panics
    ///
    /// Panics if the version counter would overflow `u64`.
    pub fn apply_changes(&mut self, changes: TodoChanges, now: OffsetDateTime) {
        if let Some(title) = changes.title {
            self.title = title;
        }
        match changes.description {
            DescriptionChange::Keep => {}
            DescriptionChange::Clear => self.description = None,
            DescriptionChange::Set(description) => self.description = Some(description),
        }
        if let Some(completed) = changes.completed {
            self.completed = completed;
        }
        self.version = self
            .version
            .checked_add(1)
            .expect("todo version overflowed u64");
        self.updated_at = now;
    }

    /// Returns the todo identifier.
    #[must_use]
    pub fn id(&self) -> TodoId {
        self.id
    }

    /// Returns the validated title.
    #[must_use]
    pub fn title(&self) -> &TodoTitle {
        &self.title
    }

    /// Returns the validated description, if present.
    #[must_use]
    pub fn description(&self) -> Option<&TodoDescription> {
        self.description.as_ref()
    }

    /// Returns whether the todo is completed.
    #[must_use]
    pub fn is_completed(&self) -> bool {
        self.completed
    }

    /// Returns the optimistic-concurrency version used for `ETag` / `If-Match`.
    #[must_use]
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Returns the creation timestamp.
    #[must_use]
    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// Returns the last-update timestamp.
    #[must_use]
    pub fn updated_at(&self) -> OffsetDateTime {
        self.updated_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: i64) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(seconds).expect("timestamp is in range")
    }

    #[test]
    fn title_is_trimmed_and_validated() {
        let title = TodoTitle::parse("  Write docs  ").expect("valid title");
        assert_eq!(title.as_str(), "Write docs", "title should be trimmed");
        assert_eq!(title.to_string(), "Write docs");

        assert_eq!(
            TodoTitle::parse("   "),
            Err(DomainError::EmptyTitle),
            "blank title must be rejected"
        );

        let longest = "a".repeat(MAX_TITLE_LEN);
        assert!(TodoTitle::parse(&longest).is_ok(), "max length is allowed");

        let too_long = "a".repeat(MAX_TITLE_LEN + 1);
        assert_eq!(
            TodoTitle::parse(&too_long),
            Err(DomainError::TitleTooLong { max: MAX_TITLE_LEN }),
            "title over the limit must be rejected"
        );
    }

    #[test]
    fn title_length_counts_characters_not_bytes() {
        let multi_byte = "é".repeat(MAX_TITLE_LEN);
        assert!(
            TodoTitle::parse(&multi_byte).is_ok(),
            "character count, not byte count, defines the limit"
        );
    }

    #[test]
    fn description_is_validated() {
        let description = TodoDescription::parse("  details  ").expect("valid description");
        assert_eq!(description.as_str(), "details");
        assert_eq!(
            TodoDescription::parse(" "),
            Err(DomainError::EmptyDescription),
            "blank description must be rejected"
        );
        let too_long = "d".repeat(MAX_DESCRIPTION_LEN + 1);
        assert_eq!(
            TodoDescription::parse(&too_long),
            Err(DomainError::DescriptionTooLong {
                max: MAX_DESCRIPTION_LEN
            }),
            "description over the limit must be rejected"
        );
    }

    #[test]
    fn todo_id_parses_uuids() {
        let id = TodoId::new();
        let parsed: TodoId = id.to_string().parse().expect("round-trip parse");
        assert_eq!(parsed, id, "id display form must parse back to the same id");
        assert_eq!(
            "not-a-uuid".parse::<TodoId>(),
            Err(DomainError::InvalidId),
            "invalid uuid must be rejected"
        );
    }

    #[test]
    fn new_todo_starts_incomplete() {
        let now = at(1_700_000_000);
        let todo = Todo::new(
            TodoTitle::parse("First task").expect("valid title"),
            None,
            now,
        );
        assert!(!todo.is_completed(), "new todo must be incomplete");
        assert_eq!(
            todo.version(),
            INITIAL_VERSION,
            "new todos start at version 1"
        );
        assert_eq!(todo.created_at(), now);
        assert_eq!(todo.updated_at(), now);
        assert!(todo.description().is_none());
    }

    #[test]
    fn apply_changes_updates_selected_fields_only() {
        let created = at(1_700_000_000);
        let updated = at(1_700_000_100);
        let mut todo = Todo::new(
            TodoTitle::parse("Original").expect("valid title"),
            Some(TodoDescription::parse("Keep me").expect("valid description")),
            created,
        );

        todo.apply_changes(
            TodoChanges {
                title: Some(TodoTitle::parse("Renamed").expect("valid title")),
                description: DescriptionChange::Keep,
                completed: Some(true),
            },
            updated,
        );
        assert_eq!(todo.title().as_str(), "Renamed");
        assert_eq!(
            todo.description().map(TodoDescription::as_str),
            Some("Keep me"),
            "Keep must preserve the existing description"
        );
        assert!(todo.is_completed());
        assert_eq!(
            todo.version(),
            INITIAL_VERSION + 1,
            "changes bump the version"
        );
        assert_eq!(todo.created_at(), created);
        assert_eq!(todo.updated_at(), updated);

        todo.apply_changes(
            TodoChanges {
                title: None,
                description: DescriptionChange::Clear,
                completed: None,
            },
            updated,
        );
        assert_eq!(todo.title().as_str(), "Renamed", "title stays unchanged");
        assert!(todo.is_completed(), "completion stays unchanged");
        assert_eq!(
            todo.version(),
            INITIAL_VERSION + 2,
            "every update bumps the version"
        );
        assert!(
            todo.description().is_none(),
            "Clear removes the description"
        );
    }
}

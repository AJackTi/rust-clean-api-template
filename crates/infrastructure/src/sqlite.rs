//! `SQLite` adapter for [`example_api_domain::TodoRepository`].
//!
//! Migrations are embedded at compile time from `crates/infrastructure/migrations`
//! and applied automatically by [`SqliteTodoRepository::connect`]. Queries are
//! executed at runtime (no compile-time `DATABASE_URL` required to build).

use std::str::FromStr;

use async_trait::async_trait;
use example_api_domain::{
    ListTodosQuery, RepositoryError, Todo, TodoDescription, TodoId, TodoPage, TodoRepository,
    TodoTitle, WriteOutcome,
};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{FromRow, SqlitePool};
use time::OffsetDateTime;
use uuid::Uuid;

/// `SQLite`-backed implementation of [`TodoRepository`].
#[derive(Debug, Clone)]
pub struct SqliteTodoRepository {
    pool: SqlitePool,
}

#[derive(Debug, FromRow)]
struct TodoRow {
    id: String,
    title: String,
    description: Option<String>,
    completed: bool,
    version: i64,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl SqliteTodoRepository {
    /// Connects to the `SQLite` database at `database_url`, creates the database
    /// file when missing, and applies the embedded migrations.
    ///
    /// File-backed databases use WAL journaling with `synchronous = NORMAL` so
    /// readers do not block writers and writes stay durable across application
    /// crashes. In-memory databases use a single connection instead.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the URL is invalid, the database cannot
    /// be opened, or a migration fails.
    pub async fn connect(database_url: &str) -> Result<Self, RepositoryError> {
        let is_memory = database_url.contains(":memory:");
        let mut options = SqliteConnectOptions::from_str(database_url)
            .map_err(|error| to_repository_error(&error))?
            .create_if_missing(true)
            .foreign_keys(true);
        if !is_memory {
            options = options
                .journal_mode(SqliteJournalMode::Wal)
                .synchronous(SqliteSynchronous::Normal);
        }
        // An in-memory database lives inside a single connection, so the pool
        // must not open more than one (file-backed databases use a small pool).
        let max_connections = if is_memory { 1 } else { 5 };
        let pool = SqlitePoolOptions::new()
            .max_connections(max_connections)
            .connect_with(options)
            .await
            .map_err(|error| to_repository_error(&error))?;
        Self::from_pool(pool).await
    }

    /// Wraps an existing pool and applies the embedded migrations.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when a migration fails.
    pub async fn from_pool(pool: SqlitePool) -> Result<Self, RepositoryError> {
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .map_err(|error| to_repository_error(&error))?;
        Ok(Self { pool })
    }

    /// Returns the underlying connection pool (useful for health checks and tests).
    #[must_use]
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    async fn miss_outcome(&self, id: TodoId) -> Result<WriteOutcome, RepositoryError> {
        let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM todos WHERE id = ?")
            .bind(id.to_string())
            .fetch_one(&self.pool)
            .await
            .map_err(|error| to_repository_error(&error))?;
        Ok(if exists > 0 {
            WriteOutcome::VersionConflict
        } else {
            WriteOutcome::NotFound
        })
    }
}

fn to_repository_error(error: &dyn std::fmt::Display) -> RepositoryError {
    RepositoryError::Unexpected(error.to_string())
}

fn row_to_todo(row: &TodoRow) -> Result<Todo, RepositoryError> {
    let uuid = Uuid::parse_str(&row.id)
        .map_err(|error| RepositoryError::Unexpected(format!("invalid stored todo id: {error}")))?;
    let title = TodoTitle::parse(&row.title)
        .map_err(|error| RepositoryError::Unexpected(format!("invalid stored title: {error}")))?;
    let description = row
        .description
        .as_deref()
        .map(TodoDescription::parse)
        .transpose()
        .map_err(|error| {
            RepositoryError::Unexpected(format!("invalid stored description: {error}"))
        })?;
    let version = u64::try_from(row.version).map_err(|error| {
        RepositoryError::Unexpected(format!("invalid stored todo version: {error}"))
    })?;
    Ok(Todo::reconstitute(
        TodoId::from_uuid(uuid),
        title,
        description,
        row.completed,
        version,
        row.created_at,
        row.updated_at,
    ))
}

#[async_trait]
impl TodoRepository for SqliteTodoRepository {
    async fn insert(&self, todo: &Todo) -> Result<(), RepositoryError> {
        let version = i64::try_from(todo.version()).map_err(|error| {
            RepositoryError::Unexpected(format!("todo version out of range: {error}"))
        })?;
        sqlx::query(
            "INSERT INTO todos (id, title, description, completed, version, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(todo.id().to_string())
        .bind(todo.title().as_str())
        .bind(todo.description().map(TodoDescription::as_str))
        .bind(todo.is_completed())
        .bind(version)
        .bind(todo.created_at())
        .bind(todo.updated_at())
        .execute(&self.pool)
        .await
        .map_err(|error| to_repository_error(&error))?;
        Ok(())
    }

    async fn find_by_id(&self, id: TodoId) -> Result<Option<Todo>, RepositoryError> {
        let row = sqlx::query_as::<_, TodoRow>(
            "SELECT id, title, description, completed, version, created_at, updated_at \
             FROM todos WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(|error| to_repository_error(&error))?;
        row.as_ref().map(row_to_todo).transpose()
    }

    async fn list(&self, query: ListTodosQuery) -> Result<TodoPage, RepositoryError> {
        let limit = i64::from(query.limit);
        let offset = i64::from(query.offset);

        let (rows, total) = if let Some(completed) = query.completed {
            let rows = sqlx::query_as::<_, TodoRow>(
                "SELECT id, title, description, completed, version, created_at, updated_at \
                 FROM todos WHERE completed = ? ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?",
            )
            .bind(completed)
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| to_repository_error(&error))?;
            let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM todos WHERE completed = ?")
                .bind(completed)
                .fetch_one(&self.pool)
                .await
                .map_err(|error| to_repository_error(&error))?;
            (rows, total)
        } else {
            let rows = sqlx::query_as::<_, TodoRow>(
                "SELECT id, title, description, completed, version, created_at, updated_at \
                 FROM todos ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?",
            )
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| to_repository_error(&error))?;
            let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM todos")
                .fetch_one(&self.pool)
                .await
                .map_err(|error| to_repository_error(&error))?;
            (rows, total)
        };

        let items = rows
            .iter()
            .map(row_to_todo)
            .collect::<Result<Vec<_>, _>>()?;
        let total = u64::try_from(total).map_err(|error| to_repository_error(&error))?;
        Ok(TodoPage { items, total })
    }

    async fn update(
        &self,
        todo: &Todo,
        expected_version: u64,
    ) -> Result<WriteOutcome, RepositoryError> {
        let version = i64::try_from(todo.version()).map_err(|error| {
            RepositoryError::Unexpected(format!("todo version out of range: {error}"))
        })?;
        let expected = i64::try_from(expected_version).map_err(|error| {
            RepositoryError::Unexpected(format!("expected version out of range: {error}"))
        })?;
        let result = sqlx::query(
            "UPDATE todos SET title = ?, description = ?, completed = ?, version = ?, updated_at = ? \
             WHERE id = ? AND version = ?",
        )
        .bind(todo.title().as_str())
        .bind(todo.description().map(TodoDescription::as_str))
        .bind(todo.is_completed())
        .bind(version)
        .bind(todo.updated_at())
        .bind(todo.id().to_string())
        .bind(expected)
        .execute(&self.pool)
        .await
        .map_err(|error| to_repository_error(&error))?;
        if result.rows_affected() > 0 {
            Ok(WriteOutcome::Applied)
        } else {
            self.miss_outcome(todo.id()).await
        }
    }

    async fn delete(
        &self,
        id: TodoId,
        expected_version: u64,
    ) -> Result<WriteOutcome, RepositoryError> {
        let expected = i64::try_from(expected_version).map_err(|error| {
            RepositoryError::Unexpected(format!("expected version out of range: {error}"))
        })?;
        let result = sqlx::query("DELETE FROM todos WHERE id = ? AND version = ?")
            .bind(id.to_string())
            .bind(expected)
            .execute(&self.pool)
            .await
            .map_err(|error| to_repository_error(&error))?;
        if result.rows_affected() > 0 {
            Ok(WriteOutcome::Applied)
        } else {
            self.miss_outcome(id).await
        }
    }

    async fn ping(&self) -> Result<(), RepositoryError> {
        let _: i64 = sqlx::query_scalar("SELECT 1")
            .fetch_one(&self.pool)
            .await
            .map_err(|error| to_repository_error(&error))?;
        Ok(())
    }
}

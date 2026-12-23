//! `PostgreSQL` adapter for [`example_api_domain::TodoRepository`].
//!
//! Migrations live in `crates/infrastructure/migrations_postgres` and are
//! embedded at compile time by [`PostgresTodoRepository::connect`]. Queries are
//! runtime-checked static SQL, so the crate builds without a database URL.
//!
//! This module is compiled only with the `postgres` feature.

use async_trait::async_trait;
use example_api_domain::{
    ListTodosQuery, RepositoryError, Todo, TodoDescription, TodoId, TodoPage, TodoRepository,
    TodoTitle, WriteOutcome,
};
use sqlx::FromRow;
use sqlx::postgres::{PgPool, PgPoolOptions};
use time::OffsetDateTime;
use uuid::Uuid;

/// `PostgreSQL`-backed implementation of [`TodoRepository`].
#[derive(Debug, Clone)]
pub struct PostgresTodoRepository {
    pool: PgPool,
}

#[derive(Debug, FromRow)]
struct TodoRow {
    id: Uuid,
    title: String,
    description: Option<String>,
    completed: bool,
    version: i64,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl PostgresTodoRepository {
    /// Connects to the `PostgreSQL` database at `database_url` and applies the
    /// embedded migrations.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the URL is invalid, the database cannot
    /// be reached, or a migration fails.
    pub async fn connect(database_url: &str) -> Result<Self, RepositoryError> {
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(database_url)
            .await
            .map_err(|error| to_repository_error(&error))?;
        Self::from_pool(pool).await
    }

    /// Wraps an existing pool and applies the embedded migrations.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when a migration fails.
    pub async fn from_pool(pool: PgPool) -> Result<Self, RepositoryError> {
        sqlx::migrate!("./migrations_postgres")
            .run(&pool)
            .await
            .map_err(|error| to_repository_error(&error))?;
        Ok(Self { pool })
    }

    /// Returns the underlying connection pool (useful for health checks and tests).
    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    async fn miss_outcome(&self, id: TodoId) -> Result<WriteOutcome, RepositoryError> {
        let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM todos WHERE id = $1")
            .bind(id.as_uuid())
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
        TodoId::from_uuid(row.id),
        title,
        description,
        row.completed,
        version,
        row.created_at,
        row.updated_at,
    ))
}

#[async_trait]
impl TodoRepository for PostgresTodoRepository {
    async fn insert(&self, todo: &Todo) -> Result<(), RepositoryError> {
        let version = i64::try_from(todo.version()).map_err(|error| {
            RepositoryError::Unexpected(format!("todo version out of range: {error}"))
        })?;
        sqlx::query(
            "INSERT INTO todos (id, title, description, completed, version, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(todo.id().as_uuid())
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
             FROM todos WHERE id = $1",
        )
        .bind(id.as_uuid())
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
                 FROM todos WHERE completed = $1 \
                 ORDER BY created_at DESC, id DESC LIMIT $2 OFFSET $3",
            )
            .bind(completed)
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| to_repository_error(&error))?;
            let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM todos WHERE completed = $1")
                .bind(completed)
                .fetch_one(&self.pool)
                .await
                .map_err(|error| to_repository_error(&error))?;
            (rows, total)
        } else {
            let rows = sqlx::query_as::<_, TodoRow>(
                "SELECT id, title, description, completed, version, created_at, updated_at \
                 FROM todos ORDER BY created_at DESC, id DESC LIMIT $1 OFFSET $2",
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
            "UPDATE todos SET title = $1, description = $2, completed = $3, version = $4, \
             updated_at = $5 WHERE id = $6 AND version = $7",
        )
        .bind(todo.title().as_str())
        .bind(todo.description().map(TodoDescription::as_str))
        .bind(todo.is_completed())
        .bind(version)
        .bind(todo.updated_at())
        .bind(todo.id().as_uuid())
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
        let result = sqlx::query("DELETE FROM todos WHERE id = $1 AND version = $2")
            .bind(id.as_uuid())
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
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map_err(|error| to_repository_error(&error))?;
        Ok(())
    }
}

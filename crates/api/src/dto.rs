//! Request and response bodies for the HTTP API.
//!
//! DTOs are transport contracts. They are intentionally separate from domain
//! entities so that API evolution does not leak into the domain model.

use example_api_application::TodoPageResult;
use example_api_domain::Todo;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utoipa::ToSchema;

/// Request body for `POST /api/v1/todos`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateTodoRequest {
    /// Todo title, trimmed and validated by the domain (1–120 characters).
    #[schema(
        example = "Write the architecture guide",
        min_length = 1,
        max_length = 120
    )]
    pub title: String,
    /// Optional description (up to 1000 characters; blank means no description).
    #[schema(example = "Document the dependency rule", max_length = 1000, nullable)]
    pub description: Option<String>,
}

/// Request body for `PATCH /api/v1/todos/{id}`.
///
/// Omitted fields stay unchanged. Send an empty string for `description` to
/// clear it.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct UpdateTodoRequest {
    /// New title, when changing it.
    #[schema(example = "Write the updated guide", min_length = 1, max_length = 120)]
    pub title: Option<String>,
    /// New description; an empty string clears the current description.
    #[schema(example = "Updated details", max_length = 1000, nullable)]
    pub description: Option<String>,
    /// New completion flag.
    #[schema(example = true)]
    pub completed: Option<bool>,
}

/// Query string for `GET /api/v1/todos`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListTodosQuery {
    /// Page size (default 20, clamped to 1–100).
    pub limit: Option<u32>,
    /// Number of items to skip (default 0).
    pub offset: Option<u32>,
    /// Filter by completion state.
    pub completed: Option<bool>,
}

/// Representation of a todo returned by the API.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TodoResponse {
    /// Todo identifier (UUID).
    #[schema(format = "uuid", example = "7dcad0bc-51c2-d2ee-f972-7028fb56b548")]
    pub id: String,
    /// Todo title.
    #[schema(example = "Write the architecture guide")]
    pub title: String,
    /// Optional description.
    #[schema(example = "Document the dependency rule", nullable)]
    pub description: Option<String>,
    /// Completion flag.
    pub completed: bool,
    /// Optimistic-concurrency version, also exposed in the `ETag` header.
    #[schema(example = 1, minimum = 1)]
    pub version: u64,
    /// Creation timestamp in RFC 3339 format (UTC).
    #[schema(format = DateTime, example = "2026-12-22T10:00:00Z")]
    pub created_at: String,
    /// Last update timestamp in RFC 3339 format (UTC).
    #[schema(format = DateTime, example = "2026-12-22T10:05:00Z")]
    pub updated_at: String,
}

/// Paginated list of todos.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TodoListResponse {
    /// Todos in this page.
    pub items: Vec<TodoResponse>,
    /// Total number of todos matching the filter, ignoring pagination.
    pub total: u64,
    /// Effective page size applied by the server.
    pub limit: u32,
    /// Effective offset applied by the server.
    pub offset: u32,
}

/// Response body for the health probes.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct HealthResponse {
    /// Current status (`ok` for liveness, `ready` for readiness).
    #[schema(example = "ok")]
    pub status: String,
}

fn rfc3339(timestamp: OffsetDateTime) -> String {
    timestamp
        .format(&Rfc3339)
        .unwrap_or_else(|_| timestamp.unix_timestamp().to_string())
}

impl From<&Todo> for TodoResponse {
    fn from(todo: &Todo) -> Self {
        Self {
            id: todo.id().to_string(),
            title: todo.title().as_str().to_owned(),
            description: todo.description().map(|d| d.as_str().to_owned()),
            completed: todo.is_completed(),
            version: todo.version(),
            created_at: rfc3339(todo.created_at()),
            updated_at: rfc3339(todo.updated_at()),
        }
    }
}

impl From<&TodoPageResult> for TodoListResponse {
    fn from(page: &TodoPageResult) -> Self {
        Self {
            items: page.items.iter().map(TodoResponse::from).collect(),
            total: page.total,
            limit: page.limit,
            offset: page.offset,
        }
    }
}

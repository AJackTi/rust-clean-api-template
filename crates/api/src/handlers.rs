//! Axum handlers: thin adapters between HTTP and the application layer.

use axum::Json;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::HeaderValue;
use axum::http::StatusCode;
use axum::http::header::LOCATION;
use axum::response::{IntoResponse, Response};
use example_api_application::{CreateTodo, ListTodos, UpdateTodo};
use example_api_domain::TodoId;

use crate::dto::{
    CreateTodoRequest, HealthResponse, ListTodosQuery, TodoListResponse, TodoResponse,
    UpdateTodoRequest,
};
use crate::error::{ApiError, ErrorResponse};
use crate::state::AppState;

fn parse_id(raw: &str) -> Result<TodoId, ApiError> {
    raw.parse::<TodoId>().map_err(|_| ApiError::BadRequest {
        code: "invalid_id",
        message: format!("`{raw}` is not a valid todo id"),
    })
}

/// Liveness probe: returns `200 OK` while the process is running.
#[utoipa::path(
    get,
    path = "/health",
    tag = "health",
    responses(
        (status = 200, description = "Service is alive", body = HealthResponse)
    )
)]
pub async fn health_live() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_owned(),
    })
}

/// Readiness probe: returns `200 OK` when the database is reachable and
/// `503 Service Unavailable` otherwise.
///
/// # Errors
///
/// Returns [`ApiError::ServiceUnavailable`] when the database cannot be reached.
#[utoipa::path(
    get,
    path = "/ready",
    tag = "health",
    responses(
        (status = 200, description = "Service is ready", body = HealthResponse),
        (status = 503, description = "Database is not ready", body = ErrorResponse)
    )
)]
pub async fn health_ready(State(state): State<AppState>) -> Result<Json<HealthResponse>, ApiError> {
    state
        .todo_service()
        .check_readiness()
        .await
        .map_err(|error| {
            tracing::warn!(error = %error, "readiness check failed");
            ApiError::ServiceUnavailable {
                code: "not_ready",
                message: "database is not ready".to_owned(),
            }
        })?;
    Ok(Json(HealthResponse {
        status: "ready".to_owned(),
    }))
}

/// Creates a new todo.
///
/// # Errors
///
/// Returns [`ApiError::BadRequest`] for malformed JSON or invalid input, and
/// [`ApiError::Internal`] when persistence fails.
#[utoipa::path(
    post,
    path = "/api/v1/todos",
    tag = "todos",
    request_body = CreateTodoRequest,
    responses(
        (status = 201, description = "Todo created; the Location header points at the new todo", body = TodoResponse),
        (status = 400, description = "Invalid input", body = ErrorResponse)
    )
)]
pub async fn create_todo(
    State(state): State<AppState>,
    payload: Result<Json<CreateTodoRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(request) = payload.map_err(|rejection| ApiError::from_json_rejection(&rejection))?;
    let todo = state
        .todo_service()
        .create(CreateTodo {
            title: request.title,
            description: request.description,
        })
        .await?;
    let location = format!("/api/v1/todos/{}", todo.id());
    let header = HeaderValue::from_str(&location).map_err(|error| {
        tracing::error!(%error, "failed to encode Location header");
        ApiError::Internal
    })?;
    let mut response = (StatusCode::CREATED, Json(TodoResponse::from(&todo))).into_response();
    response.headers_mut().insert(LOCATION, header);
    Ok(response)
}

/// Lists todos with pagination and an optional completion filter.
///
/// # Errors
///
/// Returns [`ApiError::BadRequest`] for an invalid query string and
/// [`ApiError::Internal`] when persistence fails.
#[utoipa::path(
    get,
    path = "/api/v1/todos",
    tag = "todos",
    params(
        ("limit" = Option<u32>, Query, description = "Page size (default 20, max 100)"),
        ("offset" = Option<u32>, Query, description = "Items to skip (default 0)"),
        ("completed" = Option<bool>, Query, description = "Filter by completion flag")
    ),
    responses(
        (status = 200, description = "Page of todos", body = TodoListResponse),
        (status = 400, description = "Invalid query string", body = ErrorResponse)
    )
)]
pub async fn list_todos(
    State(state): State<AppState>,
    query: Result<Query<ListTodosQuery>, QueryRejection>,
) -> Result<Json<TodoListResponse>, ApiError> {
    let Query(query) = query.map_err(|rejection| ApiError::from_query_rejection(&rejection))?;
    let page = state
        .todo_service()
        .list(ListTodos {
            limit: query.limit,
            offset: query.offset,
            completed: query.completed,
        })
        .await?;
    Ok(Json(TodoListResponse::from(&page)))
}

/// Returns one todo by id.
///
/// # Errors
///
/// Returns [`ApiError::BadRequest`] for an invalid id, [`ApiError::NotFound`]
/// when the todo does not exist, and [`ApiError::Internal`] when persistence fails.
#[utoipa::path(
    get,
    path = "/api/v1/todos/{id}",
    tag = "todos",
    params(("id" = String, Path, description = "Todo identifier (UUID)")),
    responses(
        (status = 200, description = "Todo found", body = TodoResponse),
        (status = 400, description = "Invalid todo id", body = ErrorResponse),
        (status = 404, description = "Todo not found", body = ErrorResponse)
    )
)]
pub async fn get_todo(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<Json<TodoResponse>, ApiError> {
    let id = parse_id(&raw_id)?;
    let todo = state.todo_service().get(id).await?;
    Ok(Json(TodoResponse::from(&todo)))
}

/// Partially updates a todo. Omitted fields stay unchanged; an empty
/// `description` clears it.
///
/// # Errors
///
/// Returns [`ApiError::BadRequest`] for an invalid id or payload,
/// [`ApiError::NotFound`] when the todo does not exist, and
/// [`ApiError::Internal`] when persistence fails.
#[utoipa::path(
    patch,
    path = "/api/v1/todos/{id}",
    tag = "todos",
    params(("id" = String, Path, description = "Todo identifier (UUID)")),
    request_body = UpdateTodoRequest,
    responses(
        (status = 200, description = "Todo updated", body = TodoResponse),
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 404, description = "Todo not found", body = ErrorResponse)
    )
)]
pub async fn update_todo(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
    payload: Result<Json<UpdateTodoRequest>, JsonRejection>,
) -> Result<Json<TodoResponse>, ApiError> {
    let id = parse_id(&raw_id)?;
    let Json(request) = payload.map_err(|rejection| ApiError::from_json_rejection(&rejection))?;
    let todo = state
        .todo_service()
        .update(
            id,
            UpdateTodo {
                title: request.title,
                description: request.description,
                completed: request.completed,
            },
        )
        .await?;
    Ok(Json(TodoResponse::from(&todo)))
}

/// Deletes a todo by id.
///
/// # Errors
///
/// Returns [`ApiError::BadRequest`] for an invalid id, [`ApiError::NotFound`]
/// when the todo does not exist, and [`ApiError::Internal`] when persistence fails.
#[utoipa::path(
    delete,
    path = "/api/v1/todos/{id}",
    tag = "todos",
    params(("id" = String, Path, description = "Todo identifier (UUID)")),
    responses(
        (status = 204, description = "Todo deleted"),
        (status = 400, description = "Invalid todo id", body = ErrorResponse),
        (status = 404, description = "Todo not found", body = ErrorResponse)
    )
)]
pub async fn delete_todo(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let id = parse_id(&raw_id)?;
    state.todo_service().delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Fallback handler for unknown routes: returns the uniform JSON error body.
pub async fn route_not_found() -> ApiError {
    ApiError::RouteNotFound
}

/// Fallback handler for unsupported HTTP methods: returns the uniform JSON error body.
pub async fn method_not_allowed() -> ApiError {
    ApiError::MethodNotAllowed
}

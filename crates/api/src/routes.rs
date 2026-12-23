//! Router assembly, middleware and OpenAPI documentation.

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::dto::{
    CreateTodoRequest, HealthResponse, TodoListResponse, TodoResponse, UpdateTodoRequest,
};
use crate::error::{ErrorDetail, ErrorResponse};
use crate::handlers;
use crate::state::AppState;

/// Maximum accepted request body size (1 MiB).
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

/// OpenAPI description of the HTTP API, served at `/api-docs/openapi.json`.
#[derive(Debug, OpenApi)]
#[openapi(
    info(
        title = "Clean Architecture CRUD API",
        version = env!("CARGO_PKG_VERSION"),
        description = "Example Todo CRUD API built with a clean architecture: domain, application, infrastructure and HTTP adapter crates.",
        license(name = "MIT")
    ),
    paths(
        handlers::health_live,
        handlers::health_ready,
        handlers::create_todo,
        handlers::list_todos,
        handlers::get_todo,
        handlers::update_todo,
        handlers::delete_todo
    ),
    components(schemas(
        CreateTodoRequest,
        UpdateTodoRequest,
        TodoResponse,
        TodoListResponse,
        HealthResponse,
        ErrorResponse,
        ErrorDetail
    ))
)]
pub struct ApiDoc;

/// Builds the Axum router with all routes, middleware, JSON fallbacks and
/// Swagger UI.
///
/// Middleware stack: request ID generation (`x-request-id`), HTTP tracing at
/// `INFO`, a 1 MiB body limit and propagated request IDs. Unknown routes and
/// unsupported methods return the same JSON error envelope as handler errors.
pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(handlers::health_live))
        .route("/ready", get(handlers::health_ready))
        .route(
            "/api/v1/todos",
            post(handlers::create_todo).get(handlers::list_todos),
        )
        .route(
            "/api/v1/todos/{id}",
            get(handlers::get_todo)
                .patch(handlers::update_todo)
                .delete(handlers::delete_todo),
        )
        .fallback(handlers::route_not_found)
        .method_not_allowed_fallback(handlers::method_not_allowed)
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .with_state(state);

    api.merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
}

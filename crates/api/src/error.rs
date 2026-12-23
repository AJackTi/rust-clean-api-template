//! HTTP error envelope and status mapping.

use axum::Json;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use example_api_application::ApplicationError;
use serde::Serialize;
use utoipa::ToSchema;

/// Uniform JSON body returned for every failed request.
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorResponse {
    /// Error details.
    pub error: ErrorDetail,
}

/// Stable error code and human-readable message.
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorDetail {
    /// Stable machine-readable error code (for example `not_found`).
    #[schema(example = "not_found")]
    pub code: String,
    /// Human-readable explanation of the failure.
    #[schema(example = "todo not found")]
    pub message: String,
}

/// Errors mapped to HTTP responses by [`ApiError::into_response`].
#[derive(Debug)]
#[non_exhaustive]
pub enum ApiError {
    /// The request was malformed or violated a business rule (`400 Bad Request`).
    BadRequest {
        /// Stable error code returned to the client.
        code: &'static str,
        /// Human-readable message returned to the client.
        message: String,
    },
    /// The requested todo does not exist (`404 Not Found`).
    NotFound,
    /// The request is missing a required `If-Match` precondition (`428 Precondition Required`).
    PreconditionRequired,
    /// The `If-Match` version no longer matches the stored todo (`412 Precondition Failed`).
    PreconditionFailed,
    /// The requested route does not exist (`404 Not Found`).
    RouteNotFound,
    /// The HTTP method is not supported for this route (`405 Method Not Allowed`).
    MethodNotAllowed,
    /// A dependency is temporarily unavailable (`503 Service Unavailable`).
    ServiceUnavailable {
        /// Stable error code returned to the client.
        code: &'static str,
        /// Human-readable message returned to the client.
        message: String,
    },
    /// An unexpected server-side failure (`500 Internal Server Error`).
    /// Details are logged, never returned to the client.
    Internal,
}

impl ApiError {
    /// Maps a JSON body rejection into the uniform error envelope.
    #[must_use]
    pub fn from_json_rejection(rejection: &JsonRejection) -> Self {
        Self::BadRequest {
            code: "invalid_json",
            message: rejection.body_text(),
        }
    }

    /// Maps a query string rejection into the uniform error envelope.
    #[must_use]
    pub fn from_query_rejection(rejection: &QueryRejection) -> Self {
        Self::BadRequest {
            code: "invalid_query",
            message: rejection.body_text(),
        }
    }

    fn parts(&self) -> (StatusCode, &'static str, String) {
        match self {
            Self::BadRequest { code, message } => (StatusCode::BAD_REQUEST, code, message.clone()),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "todo not found".to_owned(),
            ),
            Self::PreconditionRequired => (
                StatusCode::PRECONDITION_REQUIRED,
                "precondition_required",
                "If-Match header is required".to_owned(),
            ),
            Self::PreconditionFailed => (
                StatusCode::PRECONDITION_FAILED,
                "precondition_failed",
                "todo was modified by another request".to_owned(),
            ),
            Self::RouteNotFound => (
                StatusCode::NOT_FOUND,
                "route_not_found",
                "route not found".to_owned(),
            ),
            Self::MethodNotAllowed => (
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
                "method not allowed".to_owned(),
            ),
            Self::ServiceUnavailable { code, message } => {
                (StatusCode::SERVICE_UNAVAILABLE, code, message.clone())
            }
            Self::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error".to_owned(),
            ),
        }
    }
}

impl From<ApplicationError> for ApiError {
    fn from(error: ApplicationError) -> Self {
        match error {
            ApplicationError::Validation(validation) => Self::BadRequest {
                code: "validation_error",
                message: validation.to_string(),
            },
            ApplicationError::NotFound => Self::NotFound,
            ApplicationError::VersionConflict => Self::PreconditionFailed,
            other @ ApplicationError::Repository(_) => {
                tracing::error!(error = %other, "application repository failure");
                Self::Internal
            }
            other => {
                tracing::error!(error = %other, "unexpected application error");
                Self::Internal
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = self.parts();
        let body = ErrorResponse {
            error: ErrorDetail {
                code: code.to_owned(),
                message,
            },
        };
        (status, Json(body)).into_response()
    }
}

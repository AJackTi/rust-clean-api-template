//! Inbound HTTP adapter built with Axum.
//!
//! This crate translates HTTP requests into application use-case calls and
//! translates results and errors back into JSON responses. It depends on
//! [`example_api_application`] (and [`example_api_domain`] for domain types), never on the database
//! adapter.
//!
//! * [`dto`] — request/response bodies with `serde` and `utoipa` schemas.
//! * [`error`] — uniform JSON error envelope and status mapping.
//! * [`handlers`] — Axum handlers for health and todo CRUD routes.
//! * [`routes`] — router assembly, middleware and OpenAPI/Swagger UI.

#![forbid(unsafe_code)]

pub mod dto;
pub mod error;
pub mod handlers;
pub mod routes;
pub mod state;

pub use error::{ApiError, ErrorDetail, ErrorResponse};
pub use routes::{ApiDoc, MAX_BODY_BYTES, router};
pub use state::AppState;

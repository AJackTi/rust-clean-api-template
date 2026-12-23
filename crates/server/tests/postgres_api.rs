//! End-to-end HTTP test for the optional `postgres` backend. Ignored by
//! default; run with `TEST_DATABASE_URL=... cargo test -p example-api
//! --features postgres --test postgres_api -- --ignored`.

#![cfg(feature = "postgres")]

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, StatusCode, header};
use example_api::AppConfig;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

async fn test_app() -> Router {
    let database_url = std::env::var("TEST_DATABASE_URL")
        .expect("TEST_DATABASE_URL must be set to run the ignored PostgreSQL tests");
    let config = AppConfig::new(
        "127.0.0.1:0".parse().expect("valid socket address"),
        database_url.clone(),
    );
    let app = example_api::build_app(&config)
        .await
        .expect("app must build against PostgreSQL");
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&database_url)
        .await
        .expect("admin connection succeeds");
    sqlx::query("TRUNCATE todos")
        .execute(&pool)
        .await
        .expect("todos should truncate");
    pool.close().await;
    app
}

async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
    headers: &[(&str, &str)],
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = axum::http::Request::builder().method(method).uri(uri);
    let raw = body.map(|value| value.to_string());
    if raw.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let request = builder
        .body(raw.map_or_else(Body::empty, Body::from))
        .expect("valid HTTP request");
    let response = app
        .clone()
        .oneshot(request)
        .await
        .expect("router should never fail at the service level");
    let status = response.status();
    let response_headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("response body should collect")
        .to_bytes();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("response body must be valid JSON")
    };
    (status, response_headers, body)
}

fn etag(headers: &HeaderMap) -> &str {
    headers
        .get(header::ETAG)
        .and_then(|value| value.to_str().ok())
        .expect("response carries an ETag header")
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable PostgreSQL database"]
async fn postgres_http_api_enforces_etags_and_readiness() {
    let app = test_app().await;

    let (status, _, ready) = send(&app, Method::GET, "/ready", None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ready["status"], "ready", "readiness pings PostgreSQL");

    let (status, headers, created) = send(
        &app,
        Method::POST,
        "/api/v1/todos",
        Some(json!({ "title": "  Postgres todo  ", "description": "durable" })),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["title"], "Postgres todo");
    assert_eq!(created["version"], 1);
    assert_eq!(etag(&headers), "\"1\"");
    let id = created["id"].as_str().expect("id present").to_owned();
    let uri = format!("/api/v1/todos/{id}");

    let (status, _, missing) = send(
        &app,
        Method::PATCH,
        &uri,
        Some(json!({ "completed": true })),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::PRECONDITION_REQUIRED);
    assert_eq!(missing["error"]["code"], "precondition_required");

    let (status, headers, updated) = send(
        &app,
        Method::PATCH,
        &uri,
        Some(json!({ "title": "Updated on PostgreSQL", "completed": true })),
        &[("if-match", "\"1\"")],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["title"], "Updated on PostgreSQL");
    assert_eq!(updated["completed"], true);
    assert_eq!(updated["version"], 2);
    assert_eq!(etag(&headers), "\"2\"");

    let (status, _, stale) = send(
        &app,
        Method::PATCH,
        &uri,
        Some(json!({ "completed": false })),
        &[("if-match", "\"1\"")],
    )
    .await;
    assert_eq!(status, StatusCode::PRECONDITION_FAILED);
    assert_eq!(stale["error"]["code"], "precondition_failed");

    let (status, headers, fetched) = send(&app, Method::GET, &uri, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched["version"], 2);
    assert_eq!(etag(&headers), "\"2\"");

    let (status, _, _) = send(&app, Method::DELETE, &uri, None, &[("if-match", "\"1\"")]).await;
    assert_eq!(status, StatusCode::PRECONDITION_FAILED);

    let (status, _, _) = send(&app, Method::DELETE, &uri, None, &[("if-match", "\"2\"")]).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _, gone) = send(&app, Method::GET, &uri, None, &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(gone["error"]["code"], "not_found");
}

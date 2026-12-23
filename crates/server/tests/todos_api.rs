//! End-to-end HTTP tests: real SQLite database, real migrations, real Axum
//! router, exercised through `tower::ServiceExt::oneshot` (no network port).

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, StatusCode, header};
use example_api::AppConfig;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

struct TestResponse {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
}

struct CreatedTodo {
    id: String,
    version: u64,
}

async fn test_app() -> (Router, TempDir) {
    let dir = TempDir::new().expect("temp dir");
    let database_url = format!("sqlite://{}", dir.path().join("test.db").display());
    let config = AppConfig::new(
        "127.0.0.1:0".parse().expect("valid socket address"),
        database_url,
    );
    let app = example_api::build_app(&config)
        .await
        .expect("app must build with a temp database");
    (app, dir)
}

fn etag(response: &TestResponse) -> String {
    response
        .headers
        .get(header::ETAG)
        .and_then(|value| value.to_str().ok())
        .expect("response carries an ETag header")
        .to_owned()
}

async fn send_raw_with_headers(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<&str>,
    extra_headers: &[(&str, &str)],
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut builder = axum::http::Request::builder().method(method).uri(uri);
    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    for (name, value) in extra_headers {
        builder = builder.header(*name, *value);
    }
    let request = builder
        .body(body.map_or_else(Body::empty, |text| Body::from(text.to_owned())))
        .expect("valid HTTP request");
    let response = app
        .clone()
        .oneshot(request)
        .await
        .expect("router should never fail at the service level");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("response body should collect")
        .to_bytes()
        .to_vec();
    (status, headers, bytes)
}

async fn send_raw(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<&str>,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    send_raw_with_headers(app, method, uri, body, &[]).await
}

async fn send_with_headers(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
    extra_headers: &[(&str, &str)],
) -> TestResponse {
    let raw = body.map(|value| value.to_string());
    let (status, headers, bytes) =
        send_raw_with_headers(app, method, uri, raw.as_deref(), extra_headers).await;
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("response body must be valid JSON")
    };
    TestResponse {
        status,
        headers,
        body,
    }
}

async fn send(app: &Router, method: Method, uri: &str, body: Option<Value>) -> TestResponse {
    send_with_headers(app, method, uri, body, &[]).await
}

async fn send_with_version(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
    version: u64,
) -> TestResponse {
    let if_match = format!("\"{version}\"");
    send_with_headers(app, method, uri, body, &[("if-match", &if_match)]).await
}

async fn create_todo(app: &Router, title: &str) -> CreatedTodo {
    let response = send(
        app,
        Method::POST,
        "/api/v1/todos",
        Some(json!({ "title": title, "description": "details" })),
    )
    .await;
    assert_eq!(
        response.status,
        StatusCode::CREATED,
        "create must return 201"
    );
    assert_eq!(
        etag(&response),
        "\"1\"",
        "a new todo starts at version 1 with a matching ETag"
    );
    CreatedTodo {
        id: response.body["id"]
            .as_str()
            .expect("response contains an id")
            .to_owned(),
        version: response.body["version"]
            .as_u64()
            .expect("response contains a version"),
    }
}

async fn patch_todo(app: &Router, todo: &CreatedTodo, body: Value) -> TestResponse {
    send_with_version(
        app,
        Method::PATCH,
        &format!("/api/v1/todos/{}", todo.id),
        Some(body),
        todo.version,
    )
    .await
}

async fn delete_todo(app: &Router, todo: &CreatedTodo) -> TestResponse {
    send_with_version(
        app,
        Method::DELETE,
        &format!("/api/v1/todos/{}", todo.id),
        None,
        todo.version,
    )
    .await
}

#[tokio::test]
async fn health_and_readiness_probes_return_ok_with_request_id() {
    let (app, _dir) = test_app().await;

    let live = send(&app, Method::GET, "/health", None).await;
    assert_eq!(live.status, StatusCode::OK);
    assert_eq!(live.body["status"], "ok");
    assert!(
        live.headers.contains_key("x-request-id"),
        "responses must carry an x-request-id header"
    );

    let ready = send(&app, Method::GET, "/ready", None).await;
    assert_eq!(ready.status, StatusCode::OK);
    assert_eq!(ready.body["status"], "ready");
}

#[tokio::test]
async fn todo_crud_lifecycle() {
    let (app, _dir) = test_app().await;

    // Create
    let created = send(
        &app,
        Method::POST,
        "/api/v1/todos",
        Some(json!({ "title": "  Buy milk  ", "description": "  2 liters  " })),
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let id = created.body["id"].as_str().expect("id present").to_owned();
    assert_eq!(created.body["version"], 1);
    assert_eq!(etag(&created), "\"1\"");
    assert_eq!(
        created
            .headers
            .get(header::LOCATION)
            .and_then(|value| value.to_str().ok()),
        Some(format!("/api/v1/todos/{id}").as_str()),
        "Location header must point at the created todo"
    );
    assert_eq!(created.body["title"], "Buy milk");
    assert_eq!(created.body["description"], "2 liters");
    assert_eq!(created.body["completed"], false);
    assert!(
        created.body["created_at"]
            .as_str()
            .expect("timestamp string")
            .ends_with('Z'),
        "timestamps must be UTC RFC 3339"
    );

    // Read
    let fetched = send(&app, Method::GET, &format!("/api/v1/todos/{id}"), None).await;
    assert_eq!(fetched.status, StatusCode::OK);
    assert_eq!(fetched.body, created.body);
    assert_eq!(etag(&fetched), "\"1\"", "GET must expose the current ETag");

    // Update
    let updated = send_with_version(
        &app,
        Method::PATCH,
        &format!("/api/v1/todos/{id}"),
        Some(json!({ "title": "Buy oat milk", "completed": true })),
        1,
    )
    .await;
    assert_eq!(updated.status, StatusCode::OK);
    assert_eq!(updated.body["title"], "Buy oat milk");
    assert_eq!(updated.body["completed"], true);
    assert_eq!(updated.body["version"], 2);
    assert_eq!(etag(&updated), "\"2\"");
    assert_eq!(
        updated.body["description"], "2 liters",
        "omitted description must stay unchanged"
    );

    // A stale If-Match must fail with 412 and leave the todo untouched.
    let stale = send_with_version(
        &app,
        Method::PATCH,
        &format!("/api/v1/todos/{id}"),
        Some(json!({ "title": "Stale writer" })),
        1,
    )
    .await;
    assert_eq!(stale.status, StatusCode::PRECONDITION_FAILED);
    assert_eq!(stale.body["error"]["code"], "precondition_failed");
    let after_stale = send(&app, Method::GET, &format!("/api/v1/todos/{id}"), None).await;
    assert_eq!(after_stale.body, updated.body, "stale write must not apply");

    // `If-Match: *` matches any existing version and still advances it.
    let cleared = send_with_headers(
        &app,
        Method::PATCH,
        &format!("/api/v1/todos/{id}"),
        Some(json!({ "description": "   " })),
        &[("if-match", "*")],
    )
    .await;
    assert_eq!(cleared.status, StatusCode::OK);
    assert!(
        cleared.body["description"].is_null(),
        "blank description clears it"
    );
    assert_eq!(cleared.body["version"], 3);
    assert_eq!(etag(&cleared), "\"3\"");

    // Delete with the latest version
    let deleted = send_with_version(
        &app,
        Method::DELETE,
        &format!("/api/v1/todos/{id}"),
        None,
        3,
    )
    .await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert!(deleted.body.is_null(), "204 responses have no body");

    let missing = send(&app, Method::GET, &format!("/api/v1/todos/{id}"), None).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.body["error"]["code"], "not_found");
}

#[tokio::test]
async fn if_match_preconditions_guard_updates_and_deletes() {
    let (app, _dir) = test_app().await;
    let todo = create_todo(&app, "Guarded").await;
    let uri = format!("/api/v1/todos/{}", todo.id);

    // Missing, malformed and weak preconditions are rejected before the write.
    let missing_header = send(
        &app,
        Method::PATCH,
        &uri,
        Some(json!({ "completed": true })),
    )
    .await;
    assert_eq!(missing_header.status, StatusCode::PRECONDITION_REQUIRED);
    assert_eq!(
        missing_header.body["error"]["code"],
        "precondition_required"
    );

    for invalid in ["not-an-etag", "W/\"1\"", "\"1\", \"2\"", "\"abc\"", "\"\""] {
        let response = send_with_headers(
            &app,
            Method::PATCH,
            &uri,
            Some(json!({ "completed": true })),
            &[("if-match", invalid)],
        )
        .await;
        assert_eq!(
            response.status,
            StatusCode::BAD_REQUEST,
            "malformed If-Match {invalid:?} must be a 400"
        );
        assert_eq!(response.body["error"]["code"], "invalid_if_match");
    }

    let updated = patch_todo(&app, &todo, json!({ "completed": true })).await;
    assert_eq!(updated.status, StatusCode::OK);
    assert_eq!(updated.body["version"], 2);

    let stale_delete = delete_todo(&app, &todo).await;
    assert_eq!(stale_delete.status, StatusCode::PRECONDITION_FAILED);
    assert_eq!(stale_delete.body["error"]["code"], "precondition_failed");
    let still_there = send(&app, Method::GET, &uri, None).await;
    assert_eq!(
        still_there.status,
        StatusCode::OK,
        "stale delete must keep the todo"
    );

    let delete_without_header = send(&app, Method::DELETE, &uri, None).await;
    assert_eq!(
        delete_without_header.status,
        StatusCode::PRECONDITION_REQUIRED
    );

    let deleted = send_with_headers(&app, Method::DELETE, &uri, None, &[("if-match", "*")]).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);

    let unknown = send_with_version(&app, Method::DELETE, &uri, None, todo.version).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    let unknown_update = send_with_version(
        &app,
        Method::PATCH,
        &uri,
        Some(json!({ "completed": false })),
        todo.version,
    )
    .await;
    assert_eq!(unknown_update.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn create_and_update_validation_errors_use_uniform_envelope() {
    let (app, _dir) = test_app().await;

    let blank_title = send(
        &app,
        Method::POST,
        "/api/v1/todos",
        Some(json!({ "title": "   " })),
    )
    .await;
    assert_eq!(blank_title.status, StatusCode::BAD_REQUEST);
    assert_eq!(blank_title.body["error"]["code"], "validation_error");
    assert_eq!(
        blank_title.body["error"]["message"],
        "title must not be empty"
    );

    let too_long = send(
        &app,
        Method::POST,
        "/api/v1/todos",
        Some(json!({ "title": "a".repeat(121) })),
    )
    .await;
    assert_eq!(too_long.status, StatusCode::BAD_REQUEST);
    assert_eq!(too_long.body["error"]["code"], "validation_error");

    let malformed = send_raw(
        &app,
        Method::POST,
        "/api/v1/todos",
        Some("{ not valid json"),
    )
    .await;
    assert_eq!(malformed.0, StatusCode::BAD_REQUEST);
    let body: Value = serde_json::from_slice(&malformed.2).expect("error body is JSON");
    assert_eq!(body["error"]["code"], "invalid_json");

    let missing_field = send(&app, Method::POST, "/api/v1/todos", Some(json!({}))).await;
    assert_eq!(missing_field.status, StatusCode::BAD_REQUEST);
    assert_eq!(missing_field.body["error"]["code"], "invalid_json");

    let todo = create_todo(&app, "Valid title").await;
    let invalid_update = patch_todo(&app, &todo, json!({ "title": "" })).await;
    assert_eq!(invalid_update.status, StatusCode::BAD_REQUEST);
    assert_eq!(invalid_update.body["error"]["code"], "validation_error");
}

#[tokio::test]
async fn unknown_ids_invalid_ids_and_unknown_routes() {
    let (app, _dir) = test_app().await;

    let invalid = send(&app, Method::GET, "/api/v1/todos/not-a-uuid", None).await;
    assert_eq!(invalid.status, StatusCode::BAD_REQUEST);
    assert_eq!(invalid.body["error"]["code"], "invalid_id");

    let unknown = send(
        &app,
        Method::GET,
        "/api/v1/todos/6f1c9d6e-3a1f-4d1e-9a5e-2b6c1d0e7f11",
        None,
    )
    .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(unknown.body["error"]["code"], "not_found");

    let unknown_update = send_with_version(
        &app,
        Method::PATCH,
        "/api/v1/todos/6f1c9d6e-3a1f-4d1e-9a5e-2b6c1d0e7f11",
        Some(json!({ "completed": true })),
        1,
    )
    .await;
    assert_eq!(unknown_update.status, StatusCode::NOT_FOUND);

    let route_missing = send(&app, Method::GET, "/does-not-exist", None).await;
    assert_eq!(route_missing.status, StatusCode::NOT_FOUND);
    assert_eq!(route_missing.body["error"]["code"], "route_not_found");

    let method_not_allowed = send(&app, Method::PUT, "/api/v1/todos", None).await;
    assert_eq!(method_not_allowed.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(
        method_not_allowed.body["error"]["code"],
        "method_not_allowed"
    );
}

#[tokio::test]
async fn list_supports_pagination_filtering_and_clamping() {
    let (app, _dir) = test_app().await;

    let first = create_todo(&app, "First").await;
    let second = create_todo(&app, "Second").await;
    let _third = create_todo(&app, "Third").await;

    let updated = patch_todo(&app, &first, json!({ "completed": true })).await;
    assert_eq!(updated.status, StatusCode::OK);
    let updated = patch_todo(&app, &second, json!({ "completed": true })).await;
    assert_eq!(updated.status, StatusCode::OK);

    let all = send(&app, Method::GET, "/api/v1/todos", None).await;
    assert_eq!(all.status, StatusCode::OK);
    assert_eq!(all.body["total"], 3);
    assert_eq!(all.body["limit"], 20);
    assert_eq!(all.body["offset"], 0);
    assert_eq!(all.body["items"].as_array().expect("items array").len(), 3);
    assert_eq!(
        all.body["items"][0]["version"], 1,
        "list items include their concurrency version"
    );

    let completed = send(&app, Method::GET, "/api/v1/todos?completed=true", None).await;
    assert_eq!(completed.body["total"], 2);

    let paged = send(&app, Method::GET, "/api/v1/todos?limit=1&offset=1", None).await;
    assert_eq!(paged.body["total"], 3, "total ignores pagination");
    assert_eq!(paged.body["limit"], 1);
    assert_eq!(paged.body["offset"], 1);
    assert_eq!(
        paged.body["items"].as_array().expect("items array").len(),
        1
    );

    let clamped = send(&app, Method::GET, "/api/v1/todos?limit=1000", None).await;
    assert_eq!(clamped.body["limit"], 100, "limit is clamped to 100");

    let invalid_query = send(&app, Method::GET, "/api/v1/todos?limit=abc", None).await;
    assert_eq!(invalid_query.status, StatusCode::BAD_REQUEST);
    assert_eq!(invalid_query.body["error"]["code"], "invalid_query");
}

#[tokio::test]
async fn openapi_spec_and_swagger_ui_are_served() {
    let (app, _dir) = test_app().await;

    let spec = send(&app, Method::GET, "/api-docs/openapi.json", None).await;
    assert_eq!(spec.status, StatusCode::OK);
    assert!(spec.body["openapi"].is_string(), "OpenAPI version present");
    assert_eq!(spec.body["info"]["title"], "Clean Architecture CRUD API");
    assert!(
        spec.body["paths"]["/api/v1/todos"].is_object(),
        "collection route is documented"
    );
    assert!(
        spec.body["paths"]["/api/v1/todos/{id}"].is_object(),
        "item route is documented"
    );
    let todo_schema = &spec.body["components"]["schemas"]["TodoResponse"];
    assert!(todo_schema.is_object(), "schemas are documented");
    assert_eq!(
        todo_schema["properties"]["id"]["format"], "uuid",
        "todo ids must be documented as UUID strings"
    );
    assert_eq!(
        todo_schema["properties"]["version"]["type"], "integer",
        "the concurrency version must be documented"
    );
    assert_eq!(
        todo_schema["properties"]["created_at"]["format"], "date-time",
        "timestamps must be documented as date-time strings"
    );
    let patch = &spec.body["paths"]["/api/v1/todos/{id}"]["patch"];
    assert!(
        patch["responses"]["412"].is_object(),
        "stale If-Match responses must be documented"
    );
    assert!(
        patch["responses"]["428"].is_object(),
        "missing If-Match responses must be documented"
    );

    let (status, _headers, bytes) = send_raw(&app, Method::GET, "/swagger-ui/", None).await;
    assert_eq!(status, StatusCode::OK);
    let html = String::from_utf8(bytes).expect("swagger UI is UTF-8 HTML");
    assert!(
        html.to_lowercase().contains("swagger"),
        "swagger UI page should be served"
    );
}

#[tokio::test]
async fn oversized_body_is_rejected_with_the_error_envelope() {
    let (app, _dir) = test_app().await;

    let oversized_title = "x".repeat(example_api_http::MAX_BODY_BYTES + 64);
    let body = json!({ "title": oversized_title }).to_string();
    let (status, _headers, bytes) =
        send_raw(&app, Method::POST, "/api/v1/todos", Some(&body)).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    let body: Value = serde_json::from_slice(&bytes).expect("error body is JSON");
    assert_eq!(body["error"]["code"], "invalid_json");
}

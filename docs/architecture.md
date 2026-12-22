# Architecture

This document is the authoritative description of how the template is structured and
why. For the operating rules an agent must follow, see [AGENTS.md](../AGENTS.md). For a
step-by-step walkthrough of adding a resource, see
[adding-a-resource.md](adding-a-resource.md).

## Goals and non-goals

**Goals**

- A clear, compile-time-enforced separation between business rules, use cases, persistence
  and HTTP so that each can change (or be tested) independently.
- A complete CRUD reference slice (`Todo`) with validation, pagination, filtering, a
  uniform error envelope, OpenAPI documentation and a real database — not a stub.
- Zero external services: `git clone` → `cargo test` works on any machine. SQLite is
  embedded and migrations are compiled into the binary.
- Template ergonomics: one command renames the project, `cargo-generate` works, CI
  verifies formatting, lints, docs, tests, boundaries, smoke tests, dependency policy and
  the rename flow.
- Agent ergonomics: concise instructions (`AGENTS.md`), architecture and how-to docs,
  executable checks, and a project skill for adding resources.

**Non-goals (deliberate seams, not missing pieces)**

- Authentication/authorization, multi-tenancy, rate limiting, CORS, and JSON logging are
  not wired in. Their seams are described under [Extension seams](#extension-seams).
- Only one persistence adapter (SQLite) is provided. The `TodoRepository` port is the
  swap seam for PostgreSQL or another store.
- No microservices, message brokers, or background workers. This is one deployable API.

## Crate map and dependency rule

The workspace has five crates. Dependencies only point inward:

```mermaid
flowchart LR
    server["crates/server<br/>example-api<br/>composition root + binary"]
    http["crates/api<br/>example-api-http<br/>Axum · DTOs · OpenAPI · errors"]
    app["crates/application<br/>example-api-application<br/>TodoService use cases"]
    infra["crates/infrastructure<br/>example-api-infrastructure<br/>SqliteTodoRepository · SystemClock"]
    domain["crates/domain<br/>example-api-domain<br/>Todo · value objects · errors · ports"]

    server --> http
    server --> app
    server --> infra
    http --> app
    http --> domain
    app --> domain
    infra --> domain
```

| Crate (directory) | Package | May depend on (workspace) | Responsibility |
|---|---|---|---|
| `crates/domain` | `example-api-domain` | — | Entities, validated value objects, domain errors, outbound port traits |
| `crates/application` | `example-api-application` | `example-api-domain` | Use cases orchestrating ports; application errors |
| `crates/infrastructure` | `example-api-infrastructure` | `example-api-domain` | Adapters implementing ports (SQLite repository, system clock); migrations |
| `crates/api` | `example-api-http` | `example-api-domain`, `example-api-application` | Inbound HTTP adapter: DTOs, handlers, error mapping, router, OpenAPI |
| `crates/server` | `example-api` | all four | Composition root: config, dependency wiring, binary, end-to-end tests |

`scripts/check-boundaries.py` reads `cargo metadata` and fails if any crate gains a
workspace dependency outside its row. It is part of `make check` and CI. Because it keys
crates by directory, it survives template renames.

Some design notes on this shape:

- **Ports live in `domain`, not `application`.** The domain crate declares what it needs
  (`TodoRepository`, `Clock`); application use cases orchestrate those ports;
  infrastructure implements them. This keeps `application` depending only on `domain` and
  lets infrastructure implement the port without importing use-case code.
- **The HTTP adapter does not depend on infrastructure.** `crates/api` only knows
  `application` and `domain`, so a handler cannot reach for a database pool even by
  accident. `crates/server` is the only place that sees concrete adapters, and it injects
  them into `api::AppState`.
- **`server` is a library plus a binary.** `build_state` and `build_app` are public so the
  HTTP integration tests run the exact production wiring against a temporary SQLite file,
  without opening a network port.

## Layer responsibilities

### `domain` — invariants and ports

- `Todo` aggregate with private fields and validated operations: `Todo::new`,
  `Todo::reconstitute`, `Todo::apply_changes`. Fields are read through accessors.
- Value objects enforce invariants at construction ("parse, don't validate"):
  - `TodoTitle`: trimmed, 1–120 characters (character count, not bytes).
  - `TodoDescription`: trimmed, 1–1000 characters when present.
  - `TodoId`: UUID newtype parsed from strings (`FromStr`).
- `DescriptionChange` (`Keep`, `Clear`, `Set`) models PATCH semantics for the optional
  description without ambiguous `Option<Option<T>>` booleans at call sites.
- `DomainError` (non-exhaustive) carries lowercase, user-safe messages.
- `TodoRepository` and `Clock` are the outbound ports; `ListTodosQuery`, `TodoPage`,
  `RepositoryError` are their supporting types.

The crate depends only on `async-trait`, `time`, `thiserror` and `uuid` — no serde,
HTTP, database or logging crates.

### `application` — use cases

`TodoService` holds `Arc<dyn TodoRepository>` and `Arc<dyn Clock>` and exposes:

- `create(CreateTodo)` — validates title/description, stamps `created_at`/`updated_at`
  from the clock, inserts.
- `get(id)` — returns the aggregate or `ApplicationError::NotFound`.
- `list(ListTodos)` — applies defaults/clamping (`limit` default 20, clamped to 1–100;
  `offset` default 0) and optional completion filter.
- `update(id, UpdateTodo)` — validates every supplied field **before** loading the todo
  (so invalid input fails fast without touching storage), applies changes, persists; a
  lost race where the row disappears returns `NotFound`.
- `delete(id)` — deletes or returns `NotFound`.
- `check_readiness()` — delegates to `TodoRepository::ping()`.

Inputs and outputs are plain Rust structs; the HTTP DTOs live in `crates/api` and map
into these structs. `ApplicationError` wraps `DomainError`, `NotFound`, and
`RepositoryError`. Unit tests drive the service against an in-memory fake repository and
a deterministic clock.

### `infrastructure` — outbound adapters

- `SqliteTodoRepository::connect(database_url)` parses the SQLx SQLite URL, enables
  `create_if_missing` and foreign keys, opens a pool (5 connections for files, 1 for
  in-memory databases), configures file-backed pools with WAL journaling and
  `synchronous = NORMAL`, then applies embedded migrations from
  `crates/infrastructure/migrations/` via `sqlx::migrate!`. `from_pool` is available for
  tests or custom pool setup.
- Queries use runtime-checked `sqlx::query` / `query_as` with static SQL literals and
  bound parameters (sqlx 0.9 rejects dynamically built SQL strings). Rows map
  back through domain constructors (`row_to_todo`), so corrupt rows surface as
  `RepositoryError::Unexpected` instead of invalid domain values.
- `SystemClock` implements `Clock` with `OffsetDateTime::now_utc()`.
- Integration tests in `crates/infrastructure/tests/sqlite_repository.rs` run against a
  real temporary SQLite file with the real migrations.

### `api` (`example-api-http`) — inbound HTTP adapter

- `dto.rs`: request/response types with `serde` and `utoipa::ToSchema`. Transport field
  names are `snake_case`; timestamps are RFC 3339 UTC strings (`created_at`, `updated_at`).
  The OpenAPI schema marks `id` as `format: uuid` and timestamps as `format: date-time`.
- `handlers.rs`: thin Axum handlers. JSON/query rejections are caught as
  `Result<Json<T>, JsonRejection>` / `Result<Query<T>, QueryRejection>` and converted to
  the uniform error envelope. Path ids are parsed explicitly so an invalid UUID yields a
  `400` with code `invalid_id`.
- `error.rs`: `ApiError` maps each failure to a status code and
  `{ "error": { "code", "message" } }`. Unexpected repository errors are logged with
  `tracing::error!` and returned as a generic `500 internal_error`.
- `routes.rs`: router construction, `ApiDoc` (utoipa), Swagger UI at `/swagger-ui`, the
  OpenAPI JSON at `/api-docs/openapi.json`, and the middleware stack.
- `state.rs`: `AppState` wraps `Arc<TodoService>`.

### `server` (`example-api`) — composition root

- `config.rs`: `AppConfig` from `BIND_ADDR` (default `127.0.0.1:8080`) and `DATABASE_URL`
  (default `sqlite://data.db`), with validation and unit tests.
- `lib.rs`: `build_state` (opens SQLite + wires `TodoService`), `build_app` (builds the
  router), `run` (binds a `TcpListener`, serves with graceful shutdown on `Ctrl-C` or
  `SIGTERM`).
- `main.rs`: loads `.env` if present, initializes `tracing_subscriber` with `RUST_LOG`
  (default `info`), loads config and calls `run`.
- `tests/todos_api.rs`: end-to-end HTTP tests using the real SQLite adapter, migrations
  and router through `tower::ServiceExt::oneshot`.

## Request lifecycle

Example: `POST /api/v1/todos` with `{ "title": "  Buy milk  ", "description": "2 liters" }`

1. `SetRequestIdLayer` assigns `x-request-id`; `TraceLayer` opens an `INFO` span;
   `DefaultBodyLimit` rejects bodies over 1 MiB; `PropagateRequestIdLayer` copies the id
   to the response.
2. Axum routes to `handlers::create_todo`. The body is deserialized into
   `CreateTodoRequest`; a `JsonRejection` becomes `ApiError::BadRequest { code: "invalid_json" }`.
3. The handler calls `TodoService::create(CreateTodo { .. })`.
4. `TodoTitle::parse` / `TodoDescription::parse` trim and validate; failures become
   `ApplicationError::Validation(DomainError)`.
5. `Todo::new` creates the aggregate with `TodoId::new()` (UUID v4) and timestamps from
   `Clock::now()`.
6. `TodoRepository::insert` is called on the SQLx adapter, which binds the fields into an
   `INSERT`.
7. The handler maps the aggregate to `TodoResponse`, sets `Location: /api/v1/todos/{id}`,
   and returns `201 Created`.
8. Errors from any layer funnel through `ApiError` in the HTTP adapter, producing a
   status code and the stable JSON envelope. `RepositoryError` details are logged, never
   serialized to clients.

## Domain model

```text
Todo
├── id: TodoId                UUID (v4), immutable
├── title: TodoTitle          trimmed, 1–120 chars
├── description: Option<TodoDescription>   trimmed, 1–1000 chars when present
├── completed: bool           default false
├── created_at: OffsetDateTime (UTC) set once at creation
└── updated_at: OffsetDateTime (UTC) bumped on every apply_changes

TodoChanges (partial update built by the application layer)
├── title: Option<TodoTitle>
├── description: DescriptionChange { Keep | Clear | Set(TodoDescription) }
└── completed: Option<bool>
```

PATCH semantics: omitted fields stay unchanged; `"description": ""` (or whitespace)
clears the description; a non-blank description is validated and replaces the old value.

## Persistence

Migration `crates/infrastructure/migrations/20261222000001_create_todos.sql`:

```sql
CREATE TABLE IF NOT EXISTS todos (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    description TEXT,
    completed INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_todos_completed ON todos (completed);
CREATE INDEX IF NOT EXISTS idx_todos_created_at ON todos (created_at);
```

- List queries order by `created_at DESC, id DESC` and return `total` from a matching
  `COUNT(*)` query (independent of `LIMIT`/`OFFSET`). `limit`/`offset` are bound
  parameters and never interpolated into SQL.
- Migrations are embedded into the binary at compile time and applied by
  `SqliteTodoRepository::connect`/`from_pool`; schema changes are additive migration
  files, never edits to an applied file.
- **Trade-off — runtime queries instead of `query!` macros.** Runtime queries keep the
  workspace buildable without `DATABASE_URL` or a checked-in `.sqlx` directory, which is
  valuable for templates, CI and agents. The cost is that SQL typos are caught by the
  repository tests (and at runtime), not at compile time. To upgrade a query to
  `sqlx::query!` compile-time checking, run `cargo sqlx prepare` with a migrated database
  and commit `.sqlx/`; the higher layers do not change.
- File-backed pools use WAL journaling with `synchronous = NORMAL` so readers do not
  block writers while writes survive process crashes; SQLx's default 5-second busy timeout
  handles writer contention. In-memory databases use one connection and the default
  in-memory journal mode.

## HTTP contract

Routes (all responses JSON unless noted):

| Method | Path | Success | Notes |
|---|---|---|---|
| `GET` | `/health` | `200 {"status":"ok"}` | Liveness; never touches the database |
| `GET` | `/ready` | `200 {"status":"ready"}` | Readiness; pings the repository (`503 not_ready` on failure) |
| `POST` | `/api/v1/todos` | `201` + `Location` + todo | Body `{title, description?}` |
| `GET` | `/api/v1/todos` | `200` page | Query `limit` (default 20, clamped 1–100), `offset` (default 0), `completed` (bool) |
| `GET` | `/api/v1/todos/{id}` | `200` todo | `400 invalid_id` for a non-UUID id, `404 not_found` |
| `PATCH` | `/api/v1/todos/{id}` | `200` todo | Any of `title`, `description`, `completed`; blank description clears |
| `DELETE` | `/api/v1/todos/{id}` | `204` (no body) | `404 not_found` if absent |
| `GET` | `/api-docs/openapi.json` | `200` OpenAPI document | Generated by utoipa from handlers and DTOs |
| `GET` | `/swagger-ui/` | `200` HTML | Swagger UI pointing at the OpenAPI JSON |

Todo JSON shape:

```json
{
  "id": "7dcad0bc-51c2-d2ee-f972-7028fb56b548",
  "title": "Buy milk",
  "description": "2 liters",
  "completed": false,
  "created_at": "2026-12-22T10:00:00Z",
  "updated_at": "2026-12-22T10:00:00Z"
}
```

List response:

```json
{ "items": [ /* Todo */ ], "total": 3, "limit": 20, "offset": 0 }
```

### Error envelope

Every failure — handler errors, extractor rejections, unknown routes and unsupported
methods — uses the same body:

```json
{ "error": { "code": "validation_error", "message": "title must not be empty" } }
```

| `code` | Status | When |
|---|---|---|
| `invalid_json` | 400 | Malformed JSON, missing/wrong fields, missing JSON content type, body over 1 MiB |
| `invalid_query` | 400 | Query string cannot be deserialized (e.g. `limit=abc` or `completed=maybe`) |
| `invalid_id` | 400 | Path `{id}` is not a valid UUID |
| `validation_error` | 400 | A domain invariant was violated (blank/too-long title or description) |
| `not_found` | 404 | Todo id does not exist |
| `route_not_found` | 404 | No route matches the path |
| `method_not_allowed` | 405 | Path exists but not for this HTTP method |
| `not_ready` | 503 | Readiness ping failed |
| `internal_error` | 500 | Unexpected failure; details are only logged |

The envelope is deliberately small and uniform rather than RFC 9457 problem details; all
mapping is isolated in `crates/api/src/error.rs`, so switching formats later touches one
file plus tests.

## Configuration and observability

| Variable | Default | Meaning |
|---|---|---|
| `BIND_ADDR` | `127.0.0.1:8080` | Socket address the server binds to |
| `DATABASE_URL` | `sqlite://data.db` | SQLx SQLite URL (file path or `sqlite::memory:`) |
| `RUST_LOG` | `info` | `tracing-subscriber` `EnvFilter` directive |

`.env` is loaded from the current directory when present (`dotenvy`). Each response
carries `x-request-id` (generated if absent); HTTP requests are traced at `INFO`.
Database errors are logged at `ERROR` without exposing details in responses.

## Testing strategy

| Suite | Location | Proves |
|---|---|---|
| Domain unit tests (6) | `crates/domain/src/todo.rs` | Value-object trimming/length limits (characters not bytes), errors, partial update semantics |
| Application unit tests (13) | `crates/application/src/todo.rs` | Use cases against an in-memory fake repository and deterministic clock: validation before lookup, pagination/clamping/filtering, error propagation |
| Repository integration tests (8) | `crates/infrastructure/tests/sqlite_repository.rs` | Real SQL, embedded migrations, WAL/synchronous settings and in-memory mode on temporary SQLite databases |
| Server config tests (4) | `crates/server/src/config.rs` | Defaults, overrides, invalid socket address, empty database URL |
| HTTP integration tests (7) | `crates/server/tests/todos_api.rs` | Full stack through `tower::ServiceExt::oneshot`: CRUD lifecycle, `Location` header, validation, malformed JSON, oversized body, bad ids, pagination, unknown route/method, OpenAPI formats and Swagger UI |
| Smoke test | `scripts/smoke-test.sh` | The compiled binary over real TCP: startup, health, CRUD, error envelope, OpenAPI, Swagger UI |
| Boundary check | `scripts/check-boundaries.py` | Dependency rule from the actual `cargo metadata` |

`make check` runs formatting, clippy with `-D warnings`, all tests, rustdoc with
`-D warnings`, the boundary check and the smoke test.

## Trade-offs and decisions

- **Five crates, one resource.** Extra crates add boilerplate, but they turn architecture
  rules into compiler and CI checks and keep each layer's dependencies honest. Copy the
  `Todo` slice as the pattern for the next resource.
- **SQLite by default.** No Docker or database server is required to run, test or smoke
  the API; SQLx's pool and SQL live only in `crates/infrastructure`. A PostgreSQL adapter
  implements the same `domain::TodoRepository` trait and replaces one line in
  `server::build_state`.
- **Clamping over rejecting for list limits.** `limit` is clamped to `1..=100` (so
  `limit=0` returns one item and `limit=1000` returns 100) and the effective values are
  returned in the response. This keeps list endpoints forgiving; document or change it in
  `TodoService::list` if your API prefers `400`/`422`.
- **Runtime SQLx queries.** See [Persistence](#persistence) for the reasoning and the
  compile-time-checked upgrade path.
- **One error per response.** Validation stops at the first failing field (the domain
  constructors return a single `DomainError`). Field-level aggregation would belong in
  the application layer; the error envelope already has room for an extension.
- **No auth/CORS/rate limiting.** These are deployment-specific; the template documents
  the seams rather than shipping insecure defaults.

## Extension seams

- **PostgreSQL / another store:** add `crates/infrastructure/src/postgres.rs` implementing
  `example_api_domain::TodoRepository`, add a migration under a new directory, and choose
  the adapter in `server::build_state`. `api`, `application` and `domain` do not change.
- **Authentication / authorization:** implement an Axum middleware or extractor in
  `crates/api` that validates tokens and injects a caller identity into requests; thread
  ownership into use-case inputs. `axum-extra` or `tower-http` layers fit here. Keep the
  database out of `crates/api`.
- **CORS, rate limiting, timeouts:** add `tower-http` layers in `api::routes::router`
  (CORS needs an explicit allow-list; do not enable permissive CORS by default).
- **Structured JSON logs / OpenTelemetry:** configure `tracing_subscriber` in
  `server/src/main.rs` (for example `.json()`) and add an OpenTelemetry layer; handlers
  already emit spans and errors through `tracing`.
- **Optimistic concurrency / soft delete:** extend the `Todo` aggregate with a version or
  `deleted_at` field, add the column in a new migration, and map conflicts in
  `RepositoryError`/`ApiError`.
- **Field-level validation errors:** change `ApplicationError::Validation` to carry a list
  of field violations and extend the `error` object in `crates/api/src/error.rs`.

## Dependency and lint policy

- Edition 2024, MSRV 1.94, resolver 3; shared dependency versions in
  `[workspace.dependencies]`, shared lints in `[workspace.lints]`, every crate opts in with
  `[lints] workspace = true`.
- Clippy `all` + `pedantic` plus the custom policy in `Cargo.toml` and `clippy.toml`
  (`unwrap_used`, `panic_in_result_fn`, `missing_errors_doc`, `missing_panics_doc`,
  `missing_assert_message`, `allow_attributes_without_reason`, `as_conversions`,
  `wildcard_imports`, `print_stdout/stderr`, `todo`, `dbg_macro`, ...). `clippy.toml`
  forbids boolean parameters in shared signatures and lists allowed doc identifiers.
- No `#![deny(warnings)]` in source; warnings become errors in CI via `-D warnings`.
- Tests may use `unwrap` and print. Assertions carry messages.
- `Cargo.lock` is committed; `cargo deny check` (advisories, licenses, bans, sources) and
  `typos` run in CI and via `make audit`.

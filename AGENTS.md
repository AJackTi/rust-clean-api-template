# AGENTS.md

Guidance for coding agents and humans working in this repository. Read this file first,
then [docs/architecture.md](docs/architecture.md) before changing code.

## What this repository is

A production-shaped Rust template for a **clean-architecture CRUD HTTP API**:
Axum + SQLx (SQLite by default, optional `postgres` feature) + utoipa/OpenAPI in a
five-crate Cargo workspace, with one example resource (`Todo`) implemented end to end and
optimistic concurrency (`version` + `ETag`/`If-Match`). It is also a template: placeholders
are `example-api`, `example_api` and `rust-clean-api-template`
(rename with `scripts/fill-template.sh <project-name>`).

## Commands

| Task | Command |
|---|---|
| Full local gate | `make check` (fmt, clippy, 45 tests, docs, boundaries, smoke) |
| Fast feedback | `cargo test --workspace --all-features` (2 PostgreSQL tests stay ignored) |
| PostgreSQL tests | `TEST_DATABASE_URL=... make test-postgres` |
| Lint | `cargo clippy --workspace --all-targets --all-features -- -D warnings` |
| Format | `cargo fmt --all` |
| Docs | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` |
| Architecture boundaries | `python3 scripts/check-boundaries.py` |
| End-to-end smoke test | `bash scripts/smoke-test.sh` |
| Run the server | `cargo run --bin example-api` (or `make run`) |
| Run with PostgreSQL | `DATABASE_URL=postgres://... cargo run -p example-api --features postgres --bin example-api` |
| PostgreSQL-only build | `cargo check -p example-api --no-default-features --features postgres` |
| Supply chain / spelling | `make audit` (needs `cargo-deny` and `typos`) |

The server reads `BIND_ADDR` (default `127.0.0.1:8080`) and `DATABASE_URL`
(default `sqlite://data.db`). `.env` is loaded when present. `DATABASE_URL` scheme picks
the backend: `postgres://`/`postgresql://` needs the `postgres` feature; anything else uses
SQLite (`sqlite` feature, default). Each backend applies its own embedded migrations on
connect.

## Hard rules

1. **Dependency direction** — enforced by `scripts/check-boundaries.py` and CI:
   - `crates/domain` (`example-api-domain`) depends on no workspace crate.
   - `crates/application` (`example-api-application`) depends only on `domain`.
   - `crates/infrastructure` (`example-api-infrastructure`) depends only on `domain`.
   - `crates/api` (`example-api-http`) depends only on `application` + `domain`.
   - `crates/server` (`example-api`) is the composition root and depends on all of them.
   Never add an HTTP, database or logging dependency to an inner layer.
2. **Parse, don't validate.** Newtypes (`TodoTitle`, `TodoDescription`, `TodoId`) enforce
   invariants at construction. Keep aggregate fields private and mutate through validated
   operations (`Todo::new`, `Todo::apply_changes`).
3. **Errors.** Inner layers return typed errors (`DomainError`, `RepositoryError`,
   `ApplicationError`) with lowercase `Display` text. Only the HTTP adapter maps them to
   status codes and the envelope `{ "error": { "code", "message" } }`; storage details are
   logged, never returned to clients. Optimistic-concurrency failures are
   `ApplicationError::VersionConflict` → `412 precondition_failed`.
4. **Zero warnings.** CI runs rustc, clippy (`all` + `pedantic` + the custom lint set in
   `Cargo.toml`) and rustdoc with `-D warnings`. Every public item is documented, fallible
   public functions have `# Errors`, no `unwrap()` outside tests, intentional panics use
   `expect("<reason>")`, and all crates use `#![forbid(unsafe_code)]`.
5. **Persistence.** Schema changes are new migration files in
   `crates/infrastructure/migrations/` (SQLite) and, when the resource supports it,
   `crates/infrastructure/migrations_postgres/` (PostgreSQL); never edit an applied
   migration. File-backed SQLite connections use WAL journaling and `synchronous = NORMAL`.
   Queries are runtime-checked (`sqlx::query` / `query_as`) so the workspace builds without
   a database; pass only static SQL literals (sqlx 0.9 rejects dynamic SQL strings) and
   always bind parameters. Row mapping re-validates data through domain constructors.
   Optimistic concurrency is part of the port: `update(todo, expected_version)` and
   `delete(id, expected_version)` return `WriteOutcome` and the SQL writes include
   `AND version = ?` (never overwrite blindly).`
6. **HTTP contract.** Any route or DTO change updates handlers, DTO `ToSchema` derives,
   `ApiDoc` paths/components, and the HTTP tests in `crates/server/tests/`. New error cases
   must use `ApiError` so the error envelope stays uniform. Single-resource responses carry
   `ETag: "<version>"`; `PATCH` and `DELETE` require `If-Match` (quoted version or `*`),
   returning `428 precondition_required` when missing, `400 invalid_if_match` when
   malformed and `412 precondition_failed` when stale. Reuse the helpers in
   `crates/api/src/handlers.rs` and keep response `version` in DTOs.
7. **Tests are the proof.** Add unit tests for domain/application rules, repository tests
   for SQL and version conflicts, and end-to-end HTTP tests for routes and preconditions.
   Run `make check` before claiming done; when a resource has a PostgreSQL adapter, also
   update `tests/postgres_repository.rs`/`tests/postgres_api.rs` and run
   `TEST_DATABASE_URL=... make test-postgres`.
8. **Keep the template renovatable.** `scripts/fill-template.sh` and
   `cargo-generate.toml` rewrite the template placeholders across every text file
   (including `.agents/`); derive new package, crate and module names from the existing
   project prefix instead of hard-coding a second project name.

## Adding a feature

Follow [docs/adding-a-resource.md](docs/adding-a-resource.md). Short version:
domain value objects + aggregate (with `version`) + version-guarded port → migrations →
SQLite adapter (and optionally PostgreSQL) → application use cases → HTTP DTO/handler with
`ETag`/`If-Match`/OpenAPI → tests in every layer → docs/CHANGELOG → `make check`. Project
skill: `.agents/skills/add-crud-resource/SKILL.md`.

## Where things live

| Path | Purpose |
|---|---|
| `crates/domain` | `Todo` aggregate (with `version`), value objects, `DomainError`, ports (`TodoRepository`, `WriteOutcome`, `Clock`) |
| `crates/application` | `TodoService` use cases, input/result structs, `ApplicationError` (incl. `VersionConflict`) |
| `crates/infrastructure` | `SqliteTodoRepository` (default), `PostgresTodoRepository` (`postgres` feature), `SystemClock`, embedded migrations for both stores |
| `crates/api` | Axum handlers, DTOs, `ETag`/`If-Match` helpers, `ApiError` envelope, router, OpenAPI, Swagger UI |
| `crates/server` | `AppConfig`, backend selection/wiring (`build_state`, `build_app`), `main`, SQLite + PostgreSQL integration tests |
| `docs/` | Architecture, adding a resource, publishing checklist |
| `scripts/` | Boundary check, smoke test, template rename, cargo-generate hook |
| `.agents/skills/` | Vendored `rust-best-practices` skill + project `add-crud-resource` skill |

## Agent workflow

1. Read this file and `docs/architecture.md`.
2. For a new resource or endpoint, read `docs/adding-a-resource.md`.
3. Make the smallest complete change across the layers it needs; keep the diff focused.
4. Run the relevant tests while iterating, then `make check` before reporting completion.
5. Report what changed, files touched, exact commands run with results, and anything not
   tested. Update `CHANGELOG.md` for user-visible changes.
6. Do not commit, push, publish a release, or change repository settings unless the user
   explicitly asks.

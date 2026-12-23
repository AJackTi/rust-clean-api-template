---
name: add-crud-resource
description: >-
  Add a new CRUD resource (domain entity and value objects, migration, repository
  port/adapter, application use cases, HTTP handlers, OpenAPI entries and tests) to this
  clean-architecture Rust API template. Use when asked to add an endpoint or resource,
  replace the example Todo domain with a real one, or extend the API with a new aggregate.
---

# Add a CRUD resource

Use this skill when the task is "add a new resource/entity/endpoint" to this repository.
The full walkthrough with code skeletons is in `docs/adding-a-resource.md`; read it before
editing. The rules live in `AGENTS.md` and `docs/architecture.md`.

## Procedure

1. **Read the contract.** Skim `AGENTS.md`, then `docs/adding-a-resource.md` (the
   `Project` example mirrors every file you will touch). Check
   `scripts/check-boundaries.py` for the layer rules.
2. **Write the contract down.** List fields, invariants (trim/length/enums), operations,
   error cases, endpoints and status codes before writing code.
3. **Domain first** (`crates/domain`):
   - Add value objects that validate at construction (`parse` returning `Result<_, DomainError>`)
     and an aggregate with private fields plus validated mutators.
   - Give the aggregate a `version: u64` starting at `1`; `apply_changes` increments it
     with a checked add, and expose `version()`. Extend `DomainError` with lowercase,
     user-safe messages.
   - Add the repository port trait (and query/pagination types) in `repository.rs`; reuse
     `WriteOutcome` for version-guarded `update(todo, expected_version)` and
     `delete(id, expected_version)`; add unit tests next to the code.
4. **Migrations** (`crates/infrastructure/migrations/` for SQLite, plus
   `migrations_postgres/` if the resource supports `--features postgres`): add new
   timestamped `.sql` files; never edit an applied migration. Include indexes used by
   filters/ordering and `version` columns with `DEFAULT 1`.
5. **Adapter** (`crates/infrastructure`): implement the port with `sqlx::query` /
   `query_as` using static SQL literals and bound parameters (sqlx 0.9 rejects dynamic SQL
   strings), map rows through domain constructors (`Unexpected` on corrupt data), and make
   every update/delete include `AND version = ?` returning `WriteOutcome`
   (`Applied`/`NotFound`/`VersionConflict`). Add integration tests in
   `crates/infrastructure/tests/` against a temporary SQLite database; mirror an ignored
   PostgreSQL test driven by `TEST_DATABASE_URL` when a PostgreSQL adapter is added.
6. **Use cases** (`crates/application`): add plain input/result structs and a service that
   orchestrates the port + `Clock`. Validate input before loading on update; accept
   `expected_version: Option<u64>` (`None` = wildcard `*`), reject a mismatch or a
   `WriteOutcome::VersionConflict` with `ApplicationError::VersionConflict`, and write
   against the loaded version. Add unit tests (in-memory fake, fixed clock) for normal,
   stale, wildcard and conflict cases.
7. **HTTP adapter** (`crates/api`): add request/response DTOs with `serde` + `ToSchema`
   (include `version` in responses), thin handlers with the existing
   `Result<Json<T>, JsonRejection>` pattern, explicit path id parsing, `# Errors` docs and
   `#[utoipa::path]` annotations. Single-resource responses need `ETag: "<version>"`; PATCH
   and DELETE must require `If-Match` using the existing `expected_version`/`with_etag`
   helpers and document `400 invalid_if_match`, `412 precondition_failed` and
   `428 precondition_required` responses. Register routes in `routes.rs`, and add handlers
   to `ApiDoc`'s `paths(...)` and DTOs to `components(schemas(...))`. Expose the service
   through `AppState`.
8. **Composition root** (`crates/server`): construct the adapter and service inside the
   right backend helper (`build_sqlite_service`, and `build_postgres_service` under
   `#[cfg(feature = "postgres")]`), keep the HTTP adapter free of infrastructure imports,
   and add end-to-end HTTP tests in `crates/server/tests/` (including precondition cases;
   matching ignored PostgreSQL test when applicable).
9. **Docs and changelog:** update `docs/architecture.md` (model, routes, tests), the README
   endpoint table/test counts and `CHANGELOG.md`.
10. **Prove it.** Run:

    ```bash
    cargo fmt --all
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo test --workspace --all-features
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
    python3 scripts/check-boundaries.py
    bash scripts/smoke-test.sh
    # with a PostgreSQL adapter:
    TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/clean_api_test \
      make test-postgres
    ```

    If the smoke test still targets `todos`, update it (or replace the Todo domain) so it
    exercises the new resource (including `ETag`/`If-Match`); `make check` must pass.

## Guardrails

- Never add HTTP, SQL or logging dependencies to `domain`/`application`; infrastructure
  depends only on `domain`; `crates/api` depends only on `domain` + `application`.
- No `unwrap()` outside tests; use `expect("<reason>")` for intentional panics only.
- Public items need docs; fallible public functions need `# Errors`.
- Never overwrite or delete blindly: version-guarded writes must carry
  `AND version = ?` and return `WriteOutcome`; HTTP writes must require `If-Match`.
- Keep project naming consistent: package, crate and module names derive from the project
  name chosen when the template is generated; do not introduce a second project prefix.
- Report exact commands run and their results; do not claim checks you did not run.

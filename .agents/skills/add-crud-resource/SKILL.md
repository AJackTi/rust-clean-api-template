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
   - Extend `DomainError` with lowercase, user-safe messages.
   - Add the repository port trait (and query/pagination types) in `repository.rs`; add
     unit tests next to the code.
4. **Migration** (`crates/infrastructure/migrations/`): add a new timestamped `.sql` file;
   never edit an applied migration. Include indexes used by filters/ordering.
5. **Adapter** (`crates/infrastructure`): implement the port with `sqlx::query` /
   `query_as` using static SQL literals and bound parameters (sqlx 0.9 rejects dynamic SQL
   strings), map rows through domain constructors (`Unexpected` on corrupt data), add
   integration tests in `crates/infrastructure/tests/` against a temporary SQLite database.
6. **Use cases** (`crates/application`): add plain input/result structs and a service that
   orchestrates the port + `Clock`. Validate input before loading on update. Add unit tests
   with an in-memory fake repository and a fixed clock.
7. **HTTP adapter** (`crates/api`): add request/response DTOs with `serde` + `ToSchema`,
   thin handlers with the existing `Result<Json<T>, JsonRejection>` pattern, explicit path
   id parsing, `# Errors` docs and `#[utoipa::path]` annotations. Register routes in
   `routes.rs`, and add the handlers to `ApiDoc`'s `paths(...)` and DTOs to
   `components(schemas(...))`. Expose the service through `AppState`.
8. **Composition root** (`crates/server`): construct the adapter and service in
   `build_state`, keep the HTTP adapter free of infrastructure imports, and add
   end-to-end HTTP tests in `crates/server/tests/`.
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
    ```

    If the smoke test still targets `todos`, update it (or replace the Todo domain) so it
    exercises the new resource; `make check` must pass.

## Guardrails

- Never add HTTP, SQL or logging dependencies to `domain`/`application`; infrastructure
  depends only on `domain`; `crates/api` depends only on `domain` + `application`.
- No `unwrap()` outside tests; use `expect("<reason>")` for intentional panics only.
- Public items need docs; fallible public functions need `# Errors`.
- Keep project naming consistent: package, crate and module names derive from the project
  name chosen when the template is generated; do not introduce a second project prefix.
- Report exact commands run and their results; do not claim checks you did not run.

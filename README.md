![Rust Clean Architecture CRUD API Template banner](assets/banner.svg)

# rust-clean-api-template

![Rust 1.94+](https://img.shields.io/badge/rust-1.94%2B-orange?logo=rust&logoColor=white)
![License MIT](https://img.shields.io/badge/license-MIT-blue.svg)
![Axum 0.8](https://img.shields.io/badge/axum-0.8-4f46e5)
![SQLite embedded](https://img.shields.io/badge/SQLite-embedded-003b57?logo=sqlite&logoColor=white)
![PostgreSQL optional](https://img.shields.io/badge/PostgreSQL-optional-4169e1?logo=postgresql&logoColor=white)
![OpenAPI](https://img.shields.io/badge/OpenAPI-utoipa-6b7280)
![Agent ready](https://img.shields.io/badge/agents-AGENTS.md%20%2B%20skills-16a34a)
![PRs welcome](https://img.shields.io/badge/PRs-welcome-brightgreen.svg)

[![CI](https://github.com/AJackTi/rust-clean-api-template/actions/workflows/ci.yml/badge.svg)](https://github.com/AJackTi/rust-clean-api-template/actions/workflows/ci.yml)
[![Docs](https://img.shields.io/badge/docs-rustdoc-blue)](https://ajackti.github.io/rust-clean-api-template/)

A production-shaped, **verifiable** Rust template for a clean-architecture CRUD HTTP API,
built for both humans and coding agents. Five workspace crates enforce the dependency rule
at compile time, one complete `Todo` slice demonstrates every layer end to end (Axum,
SQLx/SQLite by default with an optional PostgreSQL feature, utoipa/OpenAPI, optimistic
concurrency via `ETag`/`If-Match`), and the whole template runs with **zero external
services** in its default configuration: `git clone` → `cargo test` just works.

**Use this template** — click *Use this template* on GitHub and rename it in one command:

```bash
./scripts/fill-template.sh catalog-api
```

Or generate a fresh project with [`cargo-generate`](https://github.com/cargo-generate/cargo-generate)
(the bundled post hook renames everything for you):

```bash
cargo generate --git https://github.com/AJackTi/rust-clean-api-template --name catalog-api --allow-commands
```

## Table of Contents

- [Why this template?](#why-this-template)
- [Architecture](#architecture)
- [What is in the template](#what-is-in-the-template)
- [Quick start](#quick-start)
- [Demo](#demo)
- [Configuration](#configuration)
- [API](#api)
- [Testing and quality gates](#testing-and-quality-gates)
- [Built for coding agents](#built-for-coding-agents)
- [Make it your own](#make-it-your-own)
- [Extending the template](#extending-the-template)
- [Verification status](#verification-status)
- [Credits and sources](#credits-and-sources)
- [License](#license)

## Why this template?

The Rust ecosystem has excellent clean-architecture references. Each optimizes for a
different audience; this template takes the parts that make a **small, public, reusable
starter** work and leaves out the vendor-specific weight.

| Reference | What it does well | Trade-off | What this template borrows |
|---|---|---|---|
| [`sukjaelee/clean_axum_demo`](https://github.com/sukjaelee/clean_axum_demo) (~206★) | Complete Axum + SQLx demo: auth, files, OpenAPI, OTel, route tests | One crate with layered folders; requires PostgreSQL + Docker | Feature-complete CRUD slice, OpenAPI/Swagger, HTTP tests through the router |
| [`microsoft/task-list.rs`](https://github.com/microsoft/task-list.rs) | Strict crate-per-layer dependency flow, parse-don't-validate, RFC 7807, agent-oriented docs | Full-stack Azure (Cosmos DB, Auth0, React, Bicep) | Five-crate dependency rule, validated value objects, design docs, strict lint gate |
| [`openclosed-org/axum-harness`](https://github.com/openclosed-org/axum-harness) (~52★) | Agent-first control plane, executable gates, modular-monolith discipline | Large platform surface (outbox, workers, K3s, SOPS) | Executable architecture gates, thin commands, honest evidence labels |
| [`Dankosik/rust-service-template-rest`](https://github.com/Dankosik/rust-service-template-rest) | AI-native workflow, profiles, production contract, OpenAPI discipline | Very large ops surface for a first CRUD service | Template rename/init ergonomics, agent instructions, smoke verification |
| [`maulanasdqn/axum-backend-best-practice`](https://github.com/maulanasdqn/axum-backend-best-practice), [`gramistella/cornerstone`](https://github.com/gramistella/cornerstone) | Batteries included (auth, OAuth, 2FA, frontends) | Heavy dependencies and setup | Clean module boundaries and consistent error handling |

What this template adds on top of the references:

- **Zero-setup by default, PostgreSQL when you need it.** SQLite is embedded and
  migrations are compiled into the binary, so tests, the smoke test and local development
  need no Docker or database server. Build `--features postgres` (or
  `--no-default-features --features postgres`) and point `DATABASE_URL` at PostgreSQL to
  swap the adapter without touching domain, application or HTTP code.
- **Boundaries you can run.** `scripts/check-boundaries.py` reads `cargo metadata` and
  fails CI if any crate depends on a layer it should not.
- **One complete slice, not stubs.** Validation, pagination, filtering, PATCH semantics,
  optimistic concurrency (`version` + `ETag`/`If-Match`, `412`/`428`), request IDs, a
  uniform error envelope, OpenAPI + Swagger UI, graceful shutdown, 45 default tests
  (+2 PostgreSQL integration tests) and a real-binary smoke test.
- **Template mechanics tested in CI.** Renaming via script and generating via
  `cargo-generate` both run the full test suite in CI.
- **Agent-native from day one.** A short `AGENTS.md`, three durable docs, a project skill
  for adding a resource, and commands that either pass or fail loudly.

## Architecture

```mermaid
flowchart LR
    server["crates/server<br/>example-api<br/>composition root + binary"]
    http["crates/api<br/>example-api-http<br/>Axum · DTOs · OpenAPI · errors"]
    app["crates/application<br/>example-api-application<br/>TodoService use cases"]
    infra["crates/infrastructure<br/>example-api-infrastructure<br/>Sqlite/Postgres repositories · SystemClock"]
    domain["crates/domain<br/>example-api-domain<br/>Todo · value objects · errors · ports"]

    server --> http
    server --> app
    server --> infra
    http --> app
    http --> domain
    app --> domain
    infra --> domain
```

| Crate (directory) | Package | Depends on (workspace) | Responsibility |
|---|---|---|---|
| `crates/domain` | `example-api-domain` | — | `Todo` aggregate, value objects, `DomainError`, ports (`TodoRepository`, `Clock`) |
| `crates/application` | `example-api-application` | `domain` | `TodoService` use cases, inputs/results, `ApplicationError` |
| `crates/infrastructure` | `example-api-infrastructure` | `domain` | `SqliteTodoRepository` (default), `PostgresTodoRepository` (optional `postgres` feature), `SystemClock`, embedded migrations |
| `crates/api` | `example-api-http` | `domain`, `application` | DTOs, Axum handlers, `ApiError` envelope, router, OpenAPI, Swagger UI |
| `crates/server` | `example-api` | all four | `AppConfig`, backend selection/wiring, `main`, HTTP integration tests |

The HTTP adapter never imports infrastructure, and the domain depends on no workspace
crate. `crates/server` selects SQLite or PostgreSQL from the `DATABASE_URL` scheme at
startup. Read [docs/architecture.md](docs/architecture.md) for invariants, the request
lifecycle, persistence, error mapping, design trade-offs and extension seams.

## What is in the template

```text
crates/
  domain/                    example-api-domain: Todo, TodoTitle, TodoDescription, TodoId,
                             DomainError, TodoRepository + Clock ports (no framework deps)
  application/               example-api-application: TodoService use cases and errors
  infrastructure/            example-api-infrastructure: SqliteTodoRepository (WAL for
                             file databases), PostgresTodoRepository (optional postgres
                             feature), SystemClock, migrations/ + migrations_postgres/
  api/                       example-api-http: DTOs, handlers, ApiError, ETag/If-Match
                             handling, router, ApiDoc, Swagger UI, request-id + trace
  server/                    example-api: AppConfig, backend selection, build_state/
                             build_app/run, main.rs, HTTP integration tests (SQLite +
                             ignored PostgreSQL test)
docs/
  architecture.md            authoritative architecture, decisions and trade-offs
  adding-a-resource.md       step-by-step walkthrough for adding/replacing a CRUD resource
  publishing.md              launch checklist for making the repository public
AGENTS.md                    short contract for coding agents (rules, commands, workflow)
.agents/skills/
  rust-best-practices/       vendored skill (BeautifulRust, MIT)
  add-crud-resource/         project skill wrapping docs/adding-a-resource.md
scripts/
  check-boundaries.py        dependency-rule enforcement from cargo metadata
  smoke-test.sh              real-binary end-to-end HTTP smoke test
  fill-template.sh           one-command rename of placeholders
  cargo-generate-post.rhai   cargo-generate hook calling fill-template.sh
migrations embedded at crates/infrastructure/migrations/ (SQLite) and
migrations_postgres/ (PostgreSQL); the version column lives in
20261223000001_add_todo_version.sql
cargo-generate.toml          cargo generate support
Makefile                     check / fmt / clippy / test / test-postgres / doc / boundaries / smoke / audit
Dockerfile, .dockerignore    multi-stage release image with a non-root user
.env.example                 BIND_ADDR, DATABASE_URL, RUST_LOG
.github/                     CI, Docs (rustdoc Pages), Release, issue templates, Dependabot
CHANGELOG.md, CONTRIBUTING.md, CODE_OF_CONDUCT.md, SECURITY.md, LICENSE (MIT)
```

## Quick start

Requirements: Rust 1.94+ (edition 2024), `bash` + `python3` for the scripts. Optional:
[`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) and
[`typos`](https://github.com/crate-ci/typos) for `make audit`. No Docker, no database server
and no `DATABASE_URL` are needed to build or test the default SQLite configuration.

```bash
# Run the full local gate: fmt, clippy, tests, docs, boundaries, smoke test
make check

# Or run the server (creates data.db on first connect and applies migrations)
cargo run --bin example-api
```

In a second terminal:

```bash
# Create (the response carries ETag: "1" and body.version == 1)
curl -sS -i -X POST http://127.0.0.1:8080/api/v1/todos \
  -H 'content-type: application/json' \
  -d '{"title":"Write the architecture guide","description":"Explain the dependency rule"}'

# List (pagination + optional completed filter)
curl -sS 'http://127.0.0.1:8080/api/v1/todos?limit=5&offset=0'
curl -sS 'http://127.0.0.1:8080/api/v1/todos?completed=true'

# Read / update / delete (replace <id> and the quoted version with values
# returned by the previous request; PATCH bumps "1" to "2")
curl -sS -i http://127.0.0.1:8080/api/v1/todos/<id>
curl -sS -i -X PATCH http://127.0.0.1:8080/api/v1/todos/<id> \
  -H 'content-type: application/json' \
  -H 'If-Match: "1"' \
  -d '{"completed":true}'
curl -sS -i -X DELETE http://127.0.0.1:8080/api/v1/todos/<id> \
  -H 'If-Match: "2"'

# Health probes
curl -sS http://127.0.0.1:8080/health    # {"status":"ok"}
curl -sS http://127.0.0.1:8080/ready     # {"status":"ready"}
```

Interactive docs: <http://127.0.0.1:8080/swagger-ui/> · raw OpenAPI:
<http://127.0.0.1:8080/api-docs/openapi.json>.

`cp .env.example .env` to override `BIND_ADDR`, `DATABASE_URL` or `RUST_LOG`.

### PostgreSQL (optional)

SQLite is the default and needs no server. The optional `postgres` feature adds a second
adapter for the same `TodoRepository` port:

```bash
# Start PostgreSQL yourself (or use the CI service container), then:
export DATABASE_URL=postgres://postgres:postgres@localhost:5432/clean_api
cargo run -p example-api --features postgres --bin example-api

# Or build a PostgreSQL-only binary without the SQLite driver:
cargo build -p example-api --no-default-features --features postgres --bin example-api

# Repository + HTTP integration tests (they are #[ignore] until TEST_DATABASE_URL is set)
TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/clean_api_test make test-postgres

# Container with the PostgreSQL feature compiled in
docker build --build-arg FEATURES=postgres -t clean-api-postgres .
```

Migrations from `crates/infrastructure/migrations_postgres/` are embedded in the binary and
applied automatically on connect. Nothing in `domain`, `application` or `api` changes
between backends.

## Demo

```console
$ cargo run --bin example-api
2026-12-22T14:49:53.749758Z  INFO example_api: HTTP server listening addr=127.0.0.1:8080

$ curl -sS -i -X POST http://127.0.0.1:8080/api/v1/todos \
    -H 'content-type: application/json' \
    -d '{"title":"Write the architecture guide","description":"Explain the dependency rule"}'
HTTP/1.1 201 Created
content-type: application/json
location: /api/v1/todos/c6d8fe2d-57da-4edb-95eb-9bc12aafdaeb
etag: "1"
x-request-id: f19fce67-eb9e-4bf4-a77c-64817fdb6ae0

{"id":"c6d8fe2d-57da-4edb-95eb-9bc12aafdaeb","title":"Write the architecture guide","description":"Explain the dependency rule","completed":false,"version":1,"created_at":"2026-12-22T14:49:54.792828Z","updated_at":"2026-12-22T14:49:54.792828Z"}

$ curl -sS -X POST http://127.0.0.1:8080/api/v1/todos \
    -H 'content-type: application/json' -d '{"title":"  "}'
{"error":{"code":"validation_error","message":"title must not be empty"}}

$ bash scripts/smoke-test.sh
smoke test passed: health, readiness, CRUD, errors, OpenAPI and Swagger UI verified
```

## Configuration

| Variable | Default | Description |
|---|---|---|
| `BIND_ADDR` | `127.0.0.1:8080` | Socket address the HTTP server binds to |
| `DATABASE_URL` | `sqlite://data.db` | SQLx URL: SQLite (`sqlite://path/to/file.db`, `sqlite::memory:`) or PostgreSQL (`postgres://...` / `postgresql://...` with `--features postgres`) |
| `RUST_LOG` | `info` | `tracing-subscriber` filter (`EnvFilter` syntax) |

Cargo features on the `example-api` binary crate:

| Feature | Default | Effect |
|---|---|---|
| `sqlite` | ✅ | Compiles `SqliteTodoRepository` and SQLx's bundled SQLite |
| `postgres` | — | Compiles `PostgresTodoRepository` and SQLx's PostgreSQL driver |

The `DATABASE_URL` scheme selects the adapter at startup: `postgres://`/`postgresql://`
uses PostgreSQL (and fails clearly if the binary was built without the `postgres`
feature); any other URL uses SQLite. The binary loads `.env` from the working directory
when present (`dotenvy`); invalid values fail startup with a clear error. Each selected
store's migrations run automatically on connect.

## API

Base path `/api/v1`. Timestamps are RFC 3339 UTC strings; ids are UUIDs.

| Method | Path | Success | Notes |
|---|---|---|---|
| `GET` | `/health` | `200 {"status":"ok"}` | Liveness; does not touch the database |
| `GET` | `/ready` | `200 {"status":"ready"}` | Readiness; `503 not_ready` when the database ping fails |
| `POST` | `/api/v1/todos` | `201` + `Location` + `ETag` + todo | Body `{ "title": "...", "description": "..."? }`; starts at `version: 1` |
| `GET` | `/api/v1/todos` | `200` page | Query: `limit` (default 20, clamped 1–100), `offset` (default 0), `completed` (`true`/`false`); items include `version` |
| `GET` | `/api/v1/todos/{id}` | `200` + `ETag` + todo | `400 invalid_id` for a non-UUID id |
| `PATCH` | `/api/v1/todos/{id}` | `200` + new `ETag` + todo | Requires `If-Match`; body may contain `title`, `description`, `completed`; omitted fields stay unchanged, `"description": ""` clears it |
| `DELETE` | `/api/v1/todos/{id}` | `204` (no body) | Requires `If-Match`; `404 not_found` when absent |
| `GET` | `/api-docs/openapi.json` | `200` OpenAPI document | Generated from handlers + DTOs by utoipa |
| `GET` | `/swagger-ui/` | `200` HTML | Swagger UI |

Todo shape:

```json
{
  "id": "7dcad0bc-51c2-d2ee-f972-7028fb56b548",
  "title": "Buy milk",
  "description": "2 liters",
  "completed": false,
  "version": 1,
  "created_at": "2026-12-22T10:00:00Z",
  "updated_at": "2026-12-22T10:00:00Z"
}
```

List responses are `{ "items": [...], "total": 3, "limit": 20, "offset": 0 }`. The
OpenAPI schema marks `id` as `format: uuid`, timestamps as `format: date-time`, and
documents the `412`/`428` precondition responses.

### Optimistic concurrency (`ETag` / `If-Match`)

Every todo carries a monotonic `version` (starts at `1`, incremented on each applied
update). Single-resource responses expose it as a strong `ETag` such as `"2"`.

- `PATCH` and `DELETE` **require** `If-Match`: either the latest quoted `ETag`
  (e.g. `If-Match: "2"`) or `*` to match any existing version.
- Missing header → `428 precondition_required`.
- Malformed header (anything other than one quoted integer version or `*`) → `400 invalid_if_match`.
- Stale version → `412 precondition_failed`; the write is rejected and stored state is unchanged.
- A successful `PATCH` increments `version`, returns the new todo and the next `ETag`.
- `*` matches any current version but the application still writes against the version it
  loaded, so a concurrent change between read and write also returns `412`.

### Error envelope

Every failure shares one shape, including unknown routes, wrong methods and extractor
rejections:

```json
{ "error": { "code": "validation_error", "message": "title must not be empty" } }
```

| `code` | Status | When |
|---|---|---|
| `invalid_json` | 400 | Malformed JSON, missing/wrong fields, missing JSON content type, body over 1 MiB |
| `invalid_query` | 400 | Query string cannot be parsed (`limit=abc`, `completed=maybe`) |
| `invalid_id` | 400 | Path id is not a valid UUID |
| `validation_error` | 400 | Domain invariant violated (blank or too-long title/description) |
| `not_found` | 404 | Todo does not exist |
| `route_not_found` | 404 | Unknown path |
| `method_not_allowed` | 405 | Path exists, method does not |
| `invalid_if_match` | 400 | `If-Match` is not a single quoted version from `ETag` or `*` |
| `precondition_failed` | 412 | `If-Match` version is stale (todo was modified by another request) |
| `precondition_required` | 428 | `PATCH`/`DELETE` sent without `If-Match` |
| `not_ready` | 503 | Database readiness ping failed |
| `internal_error` | 500 | Unexpected failure; details are logged, never returned |

Request bodies are limited to 1 MiB. Responses carry `x-request-id`; requests are logged
at `INFO` with method, path, latency and status. See
[docs/architecture.md](docs/architecture.md#http-contract) for the full contract.

## Testing and quality gates

```bash
make check          # fmt-check + clippy + test + doc + boundaries + smoke
make fmt            # cargo fmt --all
make clippy         # cargo clippy --workspace --all-targets --all-features -- -D warnings
make test           # cargo test --workspace --all-features (PostgreSQL tests stay ignored)
make test-postgres  # runs the 2 ignored PostgreSQL tests (needs TEST_DATABASE_URL)
make doc            # RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
make boundaries     # python3 scripts/check-boundaries.py
make smoke          # bash scripts/smoke-test.sh
make audit          # cargo deny check + typos (optional tools)
```

| Suite | Count | What it proves |
|---|---|---|
| Domain unit tests (`crates/domain`) | 6 | Trimming, character-count boundaries, UUID parsing, partial update semantics, version increments |
| Application unit tests (`crates/application`) | 17 | Use cases against an in-memory fake repository + fixed clock; validation before lookup; pagination/filtering/clamping; stale/wildcard versions; error propagation |
| SQLite repository tests (`crates/infrastructure/tests/sqlite_repository.rs`) | 9 | Real SQL, embedded migrations, WAL/synchronous settings, in-memory mode and version-guarded updates/deletes |
| PostgreSQL repository test (`crates/infrastructure/tests/postgres_repository.rs`) | 1 (ignored) | Real PostgreSQL CRUD, listing, version conflicts and corrupt-row re-validation; runs when `TEST_DATABASE_URL` is set |
| Server config/backend tests (`crates/server/src`) | 5 | Defaults, overrides, invalid socket address, empty database URL, `DATABASE_URL` scheme detection |
| HTTP integration tests (`crates/server/tests/todos_api.rs`) | 8 | Full stack with real SQLite via `tower::ServiceExt::oneshot`: CRUD lifecycle, `ETag`/`If-Match` `412`/`428`/`400`, `Location`, error envelope, invalid ids/queries, oversized body, unknown routes/methods, OpenAPI + Swagger UI |
| PostgreSQL HTTP test (`crates/server/tests/postgres_api.rs`) | 1 (ignored) | PostgreSQL-backed router through `build_app`: readiness, ETags and preconditions |
| Smoke test (`scripts/smoke-test.sh`) | — | The compiled binary over real TCP and a throwaway database file |

**45 tests** run with plain `cargo test --workspace --all-features` (no network, Docker or
environment variables). Two PostgreSQL integration tests are marked `#[ignore]` because
they need a disposable server; CI runs them in a dedicated `postgres` job against
PostgreSQL 17 and you can run them locally with `make test-postgres` after exporting
`TEST_DATABASE_URL`. CI additionally runs on Rust 1.94 (MSRV), macOS and Windows,
`cargo-deny`, `typos`, SQLite and PostgreSQL Docker image builds, the rename script flow
and `cargo-generate`.

## Built for coding agents

Agents work best when the repository makes the right path the easy path and lets them
prove their work without guessing.

- [`AGENTS.md`](AGENTS.md) — the short contract: layout, commands, hard rules (dependency
  direction, parse-don't-validate, error mapping, zero warnings, migrations, HTTP
  contract), workflow and boundaries.
- [`docs/architecture.md`](docs/architecture.md) — request lifecycle, invariants,
  persistence, error model, testing strategy, trade-offs and extension seams.
- [`docs/adding-a-resource.md`](docs/adding-a-resource.md) — complete `Project` walkthrough
  with code skeletons and a file-by-file checklist.
- [`.agents/skills/add-crud-resource/SKILL.md`](.agents/skills/add-crud-resource/SKILL.md) —
  project skill that routes an agent through the walkthrough and the verification gate.
- `.agents/skills/rust-best-practices/` — vendored Rust engineering skill (BeautifulRust,
  MIT) covering the Google Rust Style Guide, Rust API Guidelines, Effective Rust, Rust
  Design Patterns and Microsoft's Pragmatic Rust Guidelines.
- **Executable feedback:** `make check` catches format drift, lint regressions, doc breakage,
  layer violations, SQL/route regressions and real-binary failures in one command.
- **Honest evidence:** scripts print pass/fail and exit non-zero; the docs describe what
  each test proves rather than claiming production guarantees.

## Make it your own

### One-command rename

```bash
./scripts/fill-template.sh catalog-api
# optional second argument: repository name (defaults to the project name)
./scripts/fill-template.sh catalog-api my-catalog-service
```

The script rewrites the placeholders `example-api` → `catalog-api`,
`example_api` → `catalog_api` and `rust-clean-api-template` → your repo name across every
text file (crate/package names, imports, docs, CI, scripts, Dockerfile, banner,
`.agents/`), prints a reminder to update owner-specific URLs, then runs `cargo fmt`, all
tests and the boundary check to prove the renamed workspace builds. Add `--no-test` to
skip verification (used by the cargo-generate hook). It refuses to run with the
placeholder name and validates kebab-case project names.

With cargo-generate, the `post` hook in `cargo-generate.toml` runs the same rename for
you, so `cargo generate --git <repo> --name my-api --allow-commands` produces a
ready-to-build project (the hook files themselves are not copied into the generated
project).

### Manual checklist

1. Rename with the script (above), then update the repository owner in badges/links, the
   license holder in `LICENSE`, and the discussions link in `.github/ISSUE_TEMPLATE/config.yml`.
2. Replace the example `Todo` slice with your resource by following
   [docs/adding-a-resource.md](docs/adding-a-resource.md); update `scripts/smoke-test.sh`
   and the README examples to match.
3. Edit `CHANGELOG.md` and start your own version history.
4. Run `make check` (and `make audit` if you have `cargo-deny` and `typos`).
5. Follow [docs/publishing.md](docs/publishing.md) to publish the template publicly.

## Extending the template

- **Another store (MySQL, in-memory, ...):** SQLite and PostgreSQL already implement
  `example_api_domain::TodoRepository`; add a new adapter module to `crates/infrastructure`
  (feature-gated like `postgres`) and a branch in `server::build_state`. Nothing in
  `domain`, `application` or `api` changes.
- **Auth / ownership:** add an Axum middleware or extractor in `crates/api` that turns a
  bearer token or session into a caller identity, and thread ownership through use-case
  inputs. Keep SQL out of `crates/api`.
- **CORS, timeouts, rate limits:** add `tower-http` layers in `api::routes::router` with an
  explicit allow-list (permissive CORS is intentionally not a default).
- **Compile-time-checked SQL:** run `cargo sqlx prepare` with a migrated database and commit
  `.sqlx/` to graduate selected queries from runtime checks to `sqlx::query!` macros.
- **JSON logs / OpenTelemetry:** configure `tracing_subscriber` in `crates/server/src/main.rs`;
  handlers already emit spans and errors via `tracing`.
- **Soft delete / audit log / domain events:** extend the aggregate with `deleted_at` or
  history fields, add migrations for both stores, and map new outcomes through
  `RepositoryError`/`ApplicationError` and `ApiError`. Optimistic concurrency is already
  wired through `version`, `ETag` and `If-Match`.

More detail and rationale: [docs/architecture.md](docs/architecture.md#extension-seams).

## Verification status

Verified locally on macOS (aarch64) with Rust 1.100.1 and Rust 1.94.0 (MSRV) on 2026-12-23:

| Check | Command | Result |
|---|---|---|
| Formatting | `cargo fmt --all -- --check` | clean |
| Lints | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean |
| Tests (stable 1.100.1) | `cargo test --workspace --all-features` | 45 passed, 0 failed, 2 ignored (PostgreSQL) |
| PostgreSQL integration tests | `TEST_DATABASE_URL=... make test-postgres` (PostgreSQL 14.25) | 2 passed |
| Tests (MSRV 1.94.0) | `cargo +1.94.0 test --workspace --all-features` | 45 passed, 0 failed, 2 ignored |
| PostgreSQL-only build | `cargo check -p example-api --no-default-features --features postgres` | clean |
| Docs | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` | clean (0 warnings) |
| Architecture boundaries | `python3 scripts/check-boundaries.py` | 5 crates pass |
| Smoke test (real binary) | `bash scripts/smoke-test.sh` | passed |
| Template rename | `scripts/fill-template.sh acme-todos` in a clean copy + tests + boundaries + smoke | passed |
| cargo-generate | `cargo generate --path . --name acme-todos --allow-commands` + tests + boundaries + smoke | passed |
| Supply chain | `cargo deny check` | advisories, bans, licenses, sources ok |
| Spelling | `typos` | passed |

Not verified locally: Docker image builds/runs (no Docker daemon on the machine) and the
Windows/macOS hosted runners. GitHub Actions CI runs all jobs on push: quality, MSRV,
macOS, Windows, supply-chain, spellcheck, `postgres` (PostgreSQL 17 repository + HTTP
tests), template rename, `cargo-generate`, and Docker builds for both the default SQLite
image and `--build-arg FEATURES=postgres`.

## Credits and sources

- Architecture research: [`sukjaelee/clean_axum_demo`](https://github.com/sukjaelee/clean_axum_demo),
  [`microsoft/task-list.rs`](https://github.com/microsoft/task-list.rs),
  [`openclosed-org/axum-harness`](https://github.com/openclosed-org/axum-harness),
  [`Dankosik/rust-service-template-rest`](https://github.com/Dankosik/rust-service-template-rest),
  [`maulanasdqn/axum-backend-best-practice`](https://github.com/maulanasdqn/axum-backend-best-practice),
  [`gramistella/cornerstone`](https://github.com/gramistella/cornerstone).
- Template layout, CI conventions and publishing checklist follow the sibling
  [`rust-proto-template`](https://github.com/AJackTi/rust-proto-template).
- `.agents/skills/rust-best-practices` is vendored from
  [`morganlinton/BeautifulRust`](https://github.com/morganlinton/BeautifulRust) (MIT); see
  its `LICENSE`.
- Built with [Axum](https://github.com/tokio-rs/axum), [SQLx](https://github.com/launchbadge/sqlx),
  [utoipa](https://github.com/juhaku/utoipa), [Tokio](https://tokio.rs), [tower-http](https://github.com/tower-rs/tower-http),
  [serde](https://serde.rs) and [time](https://time-rs.github.io/).

## License

MIT — see [LICENSE](LICENSE).

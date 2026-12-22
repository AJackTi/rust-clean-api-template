# Changelog

All notable changes to this template are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project adheres to
[Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-22

### Added

- Five-crate clean-architecture workspace (`example-api-domain`,
  `example-api-application`, `example-api-infrastructure`, `example-api-http` and the
  `example-api` composition root) with an inward-only dependency rule.
- Complete `Todo` CRUD slice: validated value objects (`TodoTitle`, `TodoDescription`,
  `TodoId`), `Todo` aggregate, `TodoRepository` and `Clock` ports, `TodoService` use cases,
  SQLite adapter with embedded migrations, HTTP/OpenAPI adapter and composition root.
- Axum 0.8 HTTP API: `POST/GET/PATCH/DELETE /api/v1/todos`, list pagination/filtering,
  `Location` header on create, health (`/health`) and readiness (`/ready`) probes, uniform
  `{ "error": { "code", "message" } }` envelope for handler, extractor and routing errors,
  1 MiB body limit, `x-request-id` propagation and `INFO` request tracing.
- utoipa 6 OpenAPI document at `/api-docs/openapi.json` and Swagger UI at `/swagger-ui/`
  (`utoipa-swagger-ui` 10 with vendored Swagger UI assets).
- SQLx 0.9 SQLite persistence (`SqliteTodoRepository`) using runtime-checked queries over
  static SQL literals, so the workspace builds and tests without a database server or
  `DATABASE_URL`; bundled SQLite is the patched 3.54+ series and timestamps use the
  maintained `time` crate. File-backed databases use WAL journaling with
  `synchronous = NORMAL`; in-memory databases use a single connection.
- OpenAPI schemas mark todo ids as `format: uuid` and timestamps as `format: date-time`.
- `AppConfig` (`BIND_ADDR`, `DATABASE_URL`, `RUST_LOG`), `.env` loading and graceful
  shutdown on `Ctrl-C`/`SIGTERM`.
- Test suite: 38 tests across domain unit, application use-case (in-memory fake +
  deterministic clock), repository integration (temporary SQLite + real migrations) and
  end-to-end HTTP integration (`tower::ServiceExt::oneshot`) layers.
- Quality gates: strict workspace lints (clippy `all` + `pedantic` + custom policy,
  `missing_docs`, `#![forbid(unsafe_code)]`), rustfmt, rustdoc `-D warnings`, `deny.toml`,
  `.typos.toml`, `Makefile` (`make check`, `make audit`) and CI workflows (quality, MSRV
  1.94, macOS/Windows, cargo-deny, typos, Docker build, template rename, cargo-generate)
  with least-privilege `contents: read` permissions and per-job timeouts.
- Template mechanics: `scripts/fill-template.sh` one-command placeholder rename (covers
  docs, CI and `.agents/` skill files and prints an owner-URL reminder),
  `cargo-generate.toml` + `scripts/cargo-generate-post.rhai` hook, `scripts/smoke-test.sh`
  real-binary end-to-end test, `scripts/check-boundaries.py` dependency-rule check.
- Agent-facing docs: `AGENTS.md`, `docs/architecture.md`, `docs/adding-a-resource.md`,
  `docs/publishing.md`, project skill `.agents/skills/add-crud-resource/SKILL.md` and the
  vendored `.agents/skills/rust-best-practices` skill.
- Community and launch files: `README.md` with SVG banner, `CONTRIBUTING.md`,
  `CODE_OF_CONDUCT.md`, `SECURITY.md`, issue templates, pull request template, Dependabot,
  dev container, VS Code settings, Dockerfile (non-root runtime) and `.env.example`.

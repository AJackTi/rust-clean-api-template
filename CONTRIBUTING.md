# Contributing

Thanks for taking the time to improve this template! Contributions of all sizes are
welcome — bug reports, documentation fixes, new tests and CI improvements.

## Development setup

Requirements: Rust 1.94+ (`rustup` is the easiest way to get it). `bash` and `python3`
are needed for `make boundaries` and `make smoke`. Optional tools used by `make audit`:
[`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) and
[`typos`](https://github.com/crate-ci/typos).

```bash
cargo test --workspace --all-features   # 45 tests; 2 PostgreSQL tests stay ignored
make check                              # fmt, clippy, test, doc, boundaries, smoke
TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/clean_api_test \
  make test-postgres                    # PostgreSQL repository + HTTP integration tests
make audit                              # cargo deny check + typos (optional tools)
```

Run `make check` before opening a pull request; CI runs the same commands plus MSRV
(1.94), macOS/Windows, a PostgreSQL 17 service job, the template rename flow,
`cargo-generate`, SQLite/PostgreSQL Docker builds and supply-chain checks.

## Changing the template

- **Code:** keep the dependency rule (`scripts/check-boundaries.py`) and the rules in
  [`AGENTS.md`](AGENTS.md). New public items need docs; fallible public functions need
  `# Errors`. Add tests for new behavior at the right layer (see
  [`docs/architecture.md`](docs/architecture.md#testing-strategy)).
- **Example resource:** follow [`docs/adding-a-resource.md`](docs/adding-a-resource.md).
  When changing the `Todo` API, update `docs/architecture.md`, the README examples,
  `scripts/smoke-test.sh` and `CHANGELOG.md`.
- **Placeholders:** keep `example-api`, `example_api` and `rust-clean-api-template` as the
  only project-specific names so `scripts/fill-template.sh` and `cargo-generate` keep
  working. CI runs both flows.
- **Migrations:** add a new timestamped file in `crates/infrastructure/migrations/`
  (SQLite) and, for features that should work on both stores, in
  `crates/infrastructure/migrations_postgres/`; never edit an applied migration.
- **API compatibility:** `PATCH`/`DELETE` require `If-Match`; update `ETag`/`version` in
  DTOs, OpenAPI, tests and the smoke script together.
- **Documentation:** keep `README.md`, `docs/architecture.md`, `CHANGELOG.md` and the test
  counts in sync with the code.
- Never commit build output (`target/`), local databases (`*.db`), or `.env`.

## Pull requests

1. Fork the repository and create a topic branch from `main`.
2. Keep changes focused; one concern per pull request.
3. Use [Conventional Commits](https://www.conventionalcommits.org/) for commit messages
   (`feat:`, `fix:`, `docs:`, `ci:`, `refactor:`, `test:`, `chore:`).
4. Ensure `make check` and `scripts/smoke-test.sh` pass.
5. Fill in the pull request template, including the verification commands you ran.

## Reporting bugs and requesting features

Use the GitHub issue templates. For security vulnerabilities, follow
[SECURITY.md](SECURITY.md) instead of opening a public issue.

## Code of conduct

Participation in this project is governed by the
[Code of Conduct](CODE_OF_CONDUCT.md).

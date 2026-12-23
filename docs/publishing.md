# Publishing this template

A checklist for turning this repository into a public template that people can find,
trust and use. The code is CI-ready; the steps below are the repository settings and
launch actions that popular Rust templates do.

## 1. Create the public repository

- Push `main` (an initial commit can be created locally first).
- On GitHub: **Settings → General → Template repository** ✅ (enables "Use this template").
- Add a short Description and the Topics below (GitHub search ranks by topics):
  `rust`, `rust-template`, `clean-architecture`, `axum`, `crud-api`, `rest-api`,
  `sqlx`, `sqlite`, `openapi`, `utoipa`, `hexagonal-architecture`, `ai-agents`,
  `coding-agents`, `template-repository`.
- Enable **Issues**, **Discussions** (for Q&A) and **Sponsorship** (optional).
- Add a social preview image: upload `assets/banner.svg` (or a PNG export of it).

## 2. Finish the README and links

- The CI and Docs badges point at `AJackTi/rust-clean-api-template`; if the repository is
  forked or renamed, update the badge URLs and the discussions link in
  `.github/ISSUE_TEMPLATE/config.yml`.
- Once Pages is live, confirm the rustdoc link in the README
  (`https://<owner>.github.io/<repo>/`).
- If you rename the template for your own product, run
  `./scripts/fill-template.sh <project-name>` first.

## 3. Verify CI and Pages

- Confirm every job in **Actions → CI** is green: `quality` (fmt, clippy, boundaries,
  test, docs, smoke), `msrv` (1.94), `cross-platform` (macOS, Windows), `supply-chain`
  (cargo-deny), `spellcheck` (typos), `postgres` (PostgreSQL 17 repository + HTTP tests),
  `template-rename`, `template-cargo-generate` and `docker` (SQLite + PostgreSQL builds).
- **Settings → Pages → Build and deployment → GitHub Actions** so `docs.yml` publishes the
  rustdoc site on every push to `main`.
- Make `main` a protected branch: require the CI jobs and one review before merging.
- Optionally enable Dependabot security updates (the weekly version updates are already
  configured in `.github/dependabot.yml`).

## 4. Tag the first release

```bash
git tag -a v0.1.0 -m "v0.1.0"
git push origin v0.1.0
```

Pushing a `v*` tag triggers `.github/workflows/release.yml`: it runs the test suite, builds
the release binary and attaches a Linux archive with checksum to a GitHub Release.

## 5. Check the template experience

Before announcing, verify the two adopter paths in a clean copy:

```bash
# Path A: the rename script
tmp="$(mktemp -d)" && git archive HEAD | tar -x -C "$tmp" && cd "$tmp"
./scripts/fill-template.sh acme-todos
python3 scripts/check-boundaries.py
bash scripts/smoke-test.sh

# Path B: cargo-generate
cargo generate --git https://github.com/AJackTi/rust-clean-api-template \
  --name acme-todos --allow-commands
cd acme-todos && cargo test --workspace --all-features
```

## 6. Share it (what actually gets templates stars)

- Lead with the concrete problem: most Rust CRUD templates either stay in one crate with
  layered folders, or require Docker/Postgres/auth SaaS to boot. This one enforces the
  clean-architecture boundary at the crate and CI level, runs with zero services by
  default, and ships an optional PostgreSQL adapter plus optimistic concurrency
  (`ETag`/`If-Match`).
- Show the 30-second path: `cargo run --bin example-api`, one `curl`, one Swagger UI
  screenshot, `make check`, and `./scripts/fill-template.sh my-api`.
- Submit a PR to curated lists: `awesome-rust`, `awesome-axum`, `awesome-rust-templates`,
  `awesome-clean-architecture`-style lists if present.
- Cross-post to r/rust, Hacker News (Show HN), dev.to / Medium, and Rust Discord/forum
  showcase channels — include the architecture diagram and the honest verification table.
- Keep the template fresh: review Dependabot PRs, keep a changelog entry per release, and
  respond to issues quickly. Maintained templates get recommended in comments and lists.

## 7. Optional quality extras

- **Coverage:** add `cargo llvm-cov` in CI and a Codecov/Coveralls badge once you are ready
  to maintain a coverage threshold.
- **Benchmarks:** add `criterion` benches for hot handlers or repository queries if your
  product needs them; the template stays lean without them.
- **Publishing crates:** the workspace crates are path-only and not intended for
  crates.io. Publish your own libraries separately if needed.
- **Signed releases:** add `cargo-dist` or `release-plz` if you want cross-platform binary
  artifacts and changelog automation for your generated project.

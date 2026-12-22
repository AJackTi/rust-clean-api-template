#!/usr/bin/env bash
# Renames the template for a new project.
#
# Usage:
#   ./scripts/fill-template.sh <project-name> [repo-name] [--no-test]
#
# Example:
#   ./scripts/fill-template.sh catalog-api
#   # placeholder `example-api`           -> `catalog-api`
#   # crate identifier `example_api`      -> `catalog_api`
#   # repo name `rust-clean-api-template` -> `catalog-api`
#
# `repo-name` defaults to `project-name`. The script rewrites every text file in
# the repository (except `.git/`, `target/` and itself), then runs `cargo fmt`
# and `cargo test` to prove the renamed workspace still builds.
# Pass `--no-test` to skip the format/test step (used by the cargo-generate hook).
set -euo pipefail

usage() {
    echo "usage: $0 <project-name> [repo-name] [--no-test]" >&2
    exit 1
}

PROJECT_NAME=""
REPO_NAME=""
RUN_TESTS=1

for arg in "$@"; do
    case "$arg" in
        --no-test)
            RUN_TESTS=0
            ;;
        -*)
            echo "error: unknown option: $arg" >&2
            usage
            ;;
        *)
            if [[ -z "$PROJECT_NAME" ]]; then
                PROJECT_NAME="$arg"
            elif [[ -z "$REPO_NAME" ]]; then
                REPO_NAME="$arg"
            else
                echo "error: too many arguments" >&2
                usage
            fi
            ;;
    esac
done

if [[ -z "$PROJECT_NAME" ]]; then
    usage
fi

REPO_NAME="${REPO_NAME:-$PROJECT_NAME}"

if [[ ! "$PROJECT_NAME" =~ ^[a-z][a-z0-9]*(-[a-z0-9]+)*$ ]]; then
    echo "error: project name must be kebab-case, e.g. catalog-api (got: $PROJECT_NAME)" >&2
    exit 1
fi

if [[ "$PROJECT_NAME" == "example-api" ]]; then
    echo "error: project name is already the template placeholder (example-api)" >&2
    exit 1
fi

if [[ ! "$REPO_NAME" =~ ^[A-Za-z0-9._-]+$ ]]; then
    echo "error: repo name contains unsupported characters (got: $REPO_NAME)" >&2
    exit 1
fi

CRATE_IDENT="${PROJECT_NAME//-/_}"

if ! command -v python3 >/dev/null 2>&1; then
    echo "error: python3 is required to rewrite the files" >&2
    exit 1
fi

cd "$(dirname "${BASH_SOURCE[0]}")/.."

python3 - "$PROJECT_NAME" "$CRATE_IDENT" "$REPO_NAME" <<'PY'
import pathlib
import sys

project_name, crate_ident, repo_name = sys.argv[1:4]
root = pathlib.Path(".")
skip_dirs = {".git", "target"}
skip_files = {pathlib.Path("scripts/fill-template.sh")}
skip_suffixes = {".db", ".db-shm", ".db-wal", ".sqlite", ".png", ".jpg", ".jpeg", ".gif", ".ico"}
replacements = {
    "example-api": project_name,
    "example_api": crate_ident,
    "rust-clean-api-template": repo_name,
}

changed = 0
for path in sorted(root.rglob("*")):
    if not path.is_file():
        continue
    rel = path.relative_to(root)
    if any(part in skip_dirs for part in rel.parts) or rel in skip_files:
        continue
    if path.suffix.lower() in skip_suffixes:
        continue
    try:
        text = path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        continue
    updated = text
    for old, new in replacements.items():
        updated = updated.replace(old, new)
    if updated != text:
        path.write_text(updated, encoding="utf-8")
        changed += 1

print(
    f"updated {changed} file(s): example-api -> {project_name}, "
    f"example_api -> {crate_ident}, rust-clean-api-template -> {repo_name}"
)
PY

if [[ "$RUN_TESTS" -eq 1 ]]; then
    cargo fmt --all
    cargo test --workspace --all-features
    python3 scripts/check-boundaries.py
    echo "done: project is now ${PROJECT_NAME} (${CRATE_IDENT})"
else
    echo "renamed to ${PROJECT_NAME} (${CRATE_IDENT}); run 'cargo test' to verify"
fi

echo "note: URLs still use the template owner; update README badges/links,"
echo "      Cargo.toml repository, .github/ISSUE_TEMPLATE/config.yml and LICENSE for your account."

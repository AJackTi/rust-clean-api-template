.PHONY: check fmt fmt-check clippy test test-postgres doc boundaries smoke run audit deny spellcheck clean

# Full local gate: formatting, lints, tests, rustdoc, architecture boundaries, smoke test.
check: fmt-check clippy test doc boundaries smoke

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

clippy:
	cargo clippy --workspace --all-targets --all-features -- -D warnings

test:
	cargo test --workspace --all-features

# Requires TEST_DATABASE_URL pointing at a disposable PostgreSQL database.
test-postgres:
	@test -n "$$TEST_DATABASE_URL" || { echo "TEST_DATABASE_URL is required" >&2; exit 1; }
	cargo test -p example-api-infrastructure --features postgres --test postgres_repository -- --ignored
	cargo test -p example-api --features postgres --test postgres_api -- --ignored

doc:
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

boundaries:
	python3 scripts/check-boundaries.py

smoke:
	bash scripts/smoke-test.sh

run:
	cargo run --bin example-api

# Optional supply-chain and spelling checks (require `cargo-deny` and `typos`).
audit: deny spellcheck

deny:
	cargo deny check

spellcheck:
	typos

clean:
	cargo clean

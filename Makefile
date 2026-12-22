.PHONY: check fmt fmt-check clippy test doc boundaries smoke run audit deny spellcheck clean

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

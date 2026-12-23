# syntax=docker/dockerfile:1

FROM rust:1.94-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
# Optional Cargo features, for example: docker build --build-arg FEATURES=postgres .
ARG FEATURES=""
RUN cargo build --release --locked -p example-api --bin example-api ${FEATURES:+--features "$FEATURES"}

FROM debian:bookworm-slim AS runtime
RUN useradd --system --uid 10001 --create-home --home-dir /app app \
    && mkdir -p /data \
    && chown app:app /data
WORKDIR /app
COPY --from=builder /app/target/release/example-api /usr/local/bin/example-api
USER app
ENV BIND_ADDR=0.0.0.0:8080 \
    DATABASE_URL=sqlite:///data/app.db \
    RUST_LOG=info
EXPOSE 8080
VOLUME ["/data"]
ENTRYPOINT ["example-api"]

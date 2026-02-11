FROM rust:1.85-bookworm AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY migrations ./migrations

RUN cargo build --release

FROM debian:bookworm-slim AS runtime
WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/tunn-rs /usr/local/bin/tunn-rs
COPY migrations ./migrations
COPY .env.example ./.env.example

ENV RUST_LOG=info
EXPOSE 3000

CMD ["/usr/local/bin/tunn-rs"]

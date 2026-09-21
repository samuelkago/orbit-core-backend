# syntax=docker/dockerfile:1

# ---- build ----------------------------------------------------------------
FROM rust:1.91-bookworm AS builder
WORKDIR /app

# 1) Build dependencies against stub sources so this layer is cached until
#    Cargo.toml / Cargo.lock change.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src/bin \
 && echo 'fn main() {}' > src/main.rs \
 && echo 'fn main() {}' > src/bin/export_schema.rs \
 && echo 'fn main() {}' > src/bin/seed_demo_users.rs \
 && echo 'fn main() {}' > src/bin/migrate.rs \
 && touch src/lib.rs \
 && cargo build --release --bin learnquest-api --bin seed_demo_users --bin migrate \
 && rm -rf src target/release/.fingerprint/learnquest* target/release/deps/learnquest* target/release/deps/liblearnquest*

# 2) Build the real application (migrations are embedded at compile time).
COPY migrations ./migrations
COPY seeds ./seeds
COPY src ./src
RUN cargo build --release --bin learnquest-api --bin seed_demo_users --bin migrate

# ---- runtime ----------------------------------------------------------------
FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --no-create-home app
COPY --from=builder /app/target/release/learnquest-api /usr/local/bin/learnquest-api
COPY --from=builder /app/target/release/seed_demo_users /usr/local/bin/seed_demo_users
COPY --from=builder /app/target/release/migrate /usr/local/bin/migrate
USER app
ENV BIND_ADDR=0.0.0.0:7777 LOG_FORMAT=json
EXPOSE 7777
HEALTHCHECK --interval=15s --timeout=3s --start-period=20s --retries=3 \
  CMD curl -fsS http://localhost:7777/health || exit 1
CMD ["learnquest-api"]

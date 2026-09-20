# LearnQuest API

Gamified learning backend: **Rust + axum + async-graphql + SQLx + PostgreSQL**.
Learners register, pick a grade and subject, take free quizzes, and earn XP, mastery and streaks.
Admins author curriculum, questions and quizzes. No AI, payments, Redis, NATS or microservices in this MVP.

## Quick start

**Option A: Docker (API + PostgreSQL)**

```bash
docker compose up --build                      # API on http://localhost:8080/graphql
docker compose --profile seed run --rm seed    # demo Grade 4 Maths content
```

**Option B: local Rust (needs Rust 1.85+, and Docker or your own PostgreSQL 16)**

```bash
cp .env.example .env        # set JWT_SECRET (openssl rand -hex 32) and check DATABASE_URL
make db-up                  # PostgreSQL in Docker (skip if you have your own)
make run                    # applies migrations on boot, serves http://localhost:8080/graphql
make seed                   # 3 topics, 10 concepts, 50 questions, 5 published quizzes
make smoke                  # end-to-end check (needs curl + jq)
```

Open http://localhost:8080/graphql for GraphiQL. The first admin is created from
`BOOTSTRAP_ADMIN_EMAIL` / `BOOTSTRAP_ADMIN_PASSWORD` in `.env`.
Without `make`/Docker for the DB: create a database, set `DATABASE_URL`, run `cargo run`, then
`psql "$DATABASE_URL" -f seeds/demo_grade4_math.sql`.

## Tests

```bash
make db-up && make test     # 36 unit + 4 integration + 2 docs tests (integration needs PostgreSQL with CREATEDB)
make lint                   # cargo fmt --check + clippy -D warnings
```

## Documentation

| File | Contents |
|---|---|
| [docs/ref.md](docs/ref.md) | one-page reference: commands, env vars, operations, business rules, source map |
| [docs/system-design.md](docs/system-design.md) | architecture, request lifecycle, quiz flow, concurrency, security, evolution path |
| [docs/graphql-queries.md](docs/graphql-queries.md) | copy-paste queries/mutations for every endpoint (validated against the schema in tests) |
| [docs/database.md](docs/database.md) | ERD, constraints, indexes, migration workflow |
| [docs/decisions.md](docs/decisions.md) | ADRs and deviations from the original spec |
| [docs/schema.graphql](docs/schema.graphql) | generated SDL (`make schema`) |

## Before production

Set `ENABLE_PLAYGROUND=false` and `ENABLE_INTROSPECTION=false`, use a strong `JWT_SECRET`, remove
`BOOTSTRAP_ADMIN_PASSWORD` after first boot, put the API behind TLS and a rate-limiting proxy
(no built-in rate limiting yet), and restrict `CORS_ALLOWED_ORIGINS`.

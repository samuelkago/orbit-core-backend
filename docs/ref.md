# LearnQuest API: Quick Reference

One-page cheat sheet. Deeper material: [system-design.md](system-design.md) ·
[graphql-queries.md](graphql-queries.md) · [database.md](database.md) · [decisions.md](decisions.md).

## Commands

| Task | Command |
|---|---|
| Check local PostgreSQL | `make db-check` |
| Run the API (applies migrations on boot) | `make run`  → http://localhost:7777/graphql |
| Load all-grade starter content and demo users | `make seed` or `cargo run --bin seed_demo_users` |
| Regenerate the deterministic CBC/CBE SQL seed | `make seed-generate` |
| End-to-end check against a running server | `make smoke` |
| All tests (needs PostgreSQL) | `make test` |
| Format + lint (CI gate) | `make lint` |
| Regenerate `docs/schema.graphql` | `make schema` |

## Endpoints

| Method & path | Purpose |
|---|---|
| `POST /graphql` | The API. Send `Authorization: Bearer <accessToken>` for protected operations |
| `GET /graphql` | GraphiQL IDE (only when `ENABLE_PLAYGROUND=true`, else 404) |
| `GET /health` | Liveness: process is up |
| `GET /ready` | Readiness: database reachable (503 otherwise) |

## Configuration (environment variables)

| Variable | Default | Notes |
|---|---|---|
| `DATABASE_URL` | **required** | `postgres://user:pass@host:5432/db` |
| `JWT_SECRET` | **required** | ≥ 32 chars. `openssl rand -hex 32` |
| `BIND_ADDR` | `0.0.0.0:7777` | |
| `DB_MAX_CONNECTIONS` | `10` | |
| `ACCESS_TOKEN_TTL_SECS` | `900` | 15 min |
| `REFRESH_TOKEN_TTL_SECS` | `2592000` | 30 days |
| `CORS_ALLOWED_ORIGINS` | `http://localhost:3000` | comma-separated, or `*` (dev only) |
| `ENABLE_PLAYGROUND` | `true` | **set `false` in production** |
| `ENABLE_INTROSPECTION` | `true` | set `false` in production if the schema is private |
| `GRAPHQL_DEPTH_LIMIT` | `10` | max query nesting |
| `GRAPHQL_COMPLEXITY_LIMIT` | `300` | max query cost |
| `FREE_QUIZZES_PER_DAY` | `5` | quizzes a learner may *start* per UTC day |
| `BOOTSTRAP_ADMIN_EMAIL` / `_PASSWORD` | unset | creates or promotes an admin at boot; remove the password afterwards |
| `RUST_LOG` | `info,learnquest=debug,…` | standard `tracing` filter |
| `LOG_FORMAT` | text | `json` for structured logs |

## Operations

**Queries**

| Operation | Auth | Returns |
|---|---|---|
| `me` | any (null if anonymous) | `User` |
| `mySubscription` | learner | current tier, active state and monthly expiry |
| `leaderboard(period?, limit?)` | public | username and XP only; `TODAY`, `THIS_WEEK`, or `OVERALL` |
| `grades` · `subjects(gradeId)` · `topics(gradeId, subjectId)` · `concepts(topicId)` | learner | curriculum lists |
| `quizzes(gradeId?, subjectId?, topicId?, limit?, offset?)` | learner | published `Quiz[]` |
| `quiz(id)` | learner | `Quiz` with learner-safe `questions` (or `null`) |
| `quizAttempt(id)` | owner | `QuizAttempt` (+ `questions`, `answers` to resume) |
| `quizResult(attemptId)` | owner | stored `QuizResult` |
| `myDashboard` | learner | level, streak, today, subject mastery, continue-learning |
| `myMastery` | learner | `Mastery[]` per concept |
| `adminQuestions` · `adminQuestion(id)` · `adminQuizzes` | **admin** | content **with the answer key** |

**Mutations**

| Operation | Auth | Effect |
|---|---|---|
| `register` · `login` · `refreshToken` | public | issue tokens |
| `logout` | learner | no-op confirmation (tokens are stateless) |
| `initializePremiumPayment` · `verifyPremiumPayment` | learner | buy or extend one month of Premium |
| `startQuiz(quizId)` | learner | create or resume an attempt; consumes a daily slot when creating |
| `answerQuestion(attemptId, questionId, optionId, timeSpentSeconds?)` | owner | record a **final** answer; returns immediate feedback |
| `submitQuiz(attemptId)` | owner | score + XP + mastery + streak (idempotent) |
| `createGrade` · `createSubject` · `assignSubjectToGrade` · `createTopic` · `createConcept` | **admin** | curriculum authoring |
| `createQuestion` · `publishQuestion` · `createQuiz` · `publishQuiz` | **admin** | content authoring (draft → publish) |

## Business rules

| Rule | Value |
|---|---|
| Points per question | `questions.points` (default 10); a quiz uses each question's own value |
| Score % | `points earned ÷ total quiz points × 100` (2 dp) |
| XP: correct answer | **+10** each |
| XP: quiz completed | **+25** (any submitted attempt) |
| XP: perfect quiz | **+50** (all questions correct) |
| Pass mark | `quizzes.pass_percentage` (default 50) |
| Levels (cumulative XP) | L1 0 · L2 100 · L3 250 · L4 500 · L5 850 · L6 1,300 · L7 1,850 · L8 2,500 · L9 3,250 · L10 4,100 · then +1,000 per level |
| Mastery update | `new = old × 0.7 + latest × 0.3`; first observation is seeded with the latest score |
| Streak | same UTC day: unchanged · next day: +1 · gap: reset to 1; `longest` is kept |
| Daily free limit | `FREE_QUIZZES_PER_DAY` (5); resuming an attempt is free |
| Time limit | optional per quiz; +5 s grace; answers rejected after expiry, submit still scores |
| Answers | final: one per question per attempt |
| Options per question | 2-6, exactly one correct, all distinct |
| Quiz size | 1-100 questions |
| Pagination | `limit` default 50, max 100 (learner) / 200 (admin) |
| Request limits | body ≤ 1 MB · timeout 30 s · depth ≤ 10 · complexity ≤ 300 |
| Passwords | 8-128 chars, Argon2id |

## Error codes (`errors[0].extensions.code`)

`UNAUTHENTICATED` · `FORBIDDEN` · `BAD_USER_INPUT` · `NOT_FOUND` · `CONFLICT` · `LIMIT_REACHED` · `INTERNAL`
(meanings and client reactions: [graphql-queries.md §6](graphql-queries.md#6-errors))

## Source map

```text
src/
├── main.rs              process bootstrap: config → DB → migrate → services → schema → serve
├── lib.rs               crate root (modules below)
├── config.rs            env → Config (fail-fast validation)
├── db.rs                pool + embedded migrations
├── error.rs             AppError (domain) and ApiError (GraphQL mapping with codes)
├── validation.rs        shared input validators
├── services.rs          composition root (wires all services)
├── http.rs              axum router, middleware, /graphql, /health, /ready
├── auth/                jwt.rs · password.rs (Argon2id) · context.rs (AuthUser, guards)
├── user/                model · repository · service       (register, login, refresh, bootstrap admin)
├── curriculum/          model · repository · service       (grades → concepts)
├── question/            model · repository · service       (question bank + options)
├── quiz/                model · repository · service       (catalogue + attempt lifecycle) ← core
├── learning/            mastery.rs · streak.rs (pure) · repository · model
├── gamification/        xp.rs · level.rs (pure) · repository (XP ledger)
├── dashboard/           read-model for the learner home screen
└── graphql/             mod · types · inputs · query · mutation (thin resolvers)
migrations/              0001…0006 SQL (embedded into the binary)
seeds/                   demo_grade4_math.sql (idempotent)
tests/                   api_flow.rs · http.rs · docs.rs
```

## Glossary

**Attempt**: one learner's run through one quiz. **Concept**: the smallest teachable unit; mastery is tracked per concept.
**Mastery**: 0-100 score of how well a learner knows a concept. **XP**: experience points; an append-only ledger with a running total on the user.
**Streak**: consecutive UTC days with at least one submitted quiz.

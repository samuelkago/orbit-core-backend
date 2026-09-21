# System Design

## 1. Purpose and scope

The MVP question this system answers: **will a learner enjoy taking quizzes and come back to improve their score?**

```text
learner:  register → login → pick Grade/Subject → take a free quiz → get scored → earn XP
          → mastery goes up → streak continues
admin:    create curriculum → create questions → create quiz → publish
```

Deliberately **out of scope** for this stage: AI tutor / question generation, payments and subscriptions, Redis, NATS,
object storage, microservices, leaderboards, parent/teacher portals, mobile apps, adaptive learning. The design keeps
seams where these plug in later (§12) without building any of them now.

## 2. System context

```text
   ┌───────────────┐          ┌───────────────┐
   │ Learner UI    │          │ Admin UI      │        (Next.js: separate project)
   └───────┬───────┘          └───────┬───────┘
           └───────────┬──────────────┘
                       │  HTTPS · JSON · POST /graphql · Bearer JWT
                       ▼
        ┌──────────────────────────────────────┐
        │   LearnQuest API  (one Rust binary)  │
        │   axum · async-graphql · sqlx        │
        └──────────────────┬───────────────────┘
                           │  SQL over TLS-capable pool (rustls)
                           ▼
                  ┌──────────────────┐
                  │  PostgreSQL 16   │
                  └──────────────────┘
```

One deployable, one database. Everything else in the original architecture (AI, cache, bus, object store) is intentionally absent.

## 3. Architectural style: modular monolith with strict layering

```text
 ┌─────────────────────────────────────────────────────────────────────────┐
 │ DELIVERY      http.rs  ·  graphql/{query,mutation,types,inputs}        │  translate transport ⇄ domain
 ├─────────────────────────────────────────────────────────────────────────┤
 │ APPLICATION   user · curriculum · question · quiz · dashboard  (service)│  use-cases, transactions, rules
 ├───────────────────────────────┬─────────────────────────────────────────┤
 │ DOMAIN LOGIC  gamification::{xp,level}  ·  learning::{mastery,streak}   │  PURE functions, no I/O
 ├───────────────────────────────┴─────────────────────────────────────────┤
 │ PERSISTENCE   */repository.rs   (SQL only)                             │  one place for every query
 └─────────────────────────────────────────────────────────────────────────┘
```

**Dependency rules** (enforced by review; each is visible in the `use` lines):

1. Delivery calls services, never repositories, never SQL.
2. Services own transactions and business rules; they call repositories and pure domain functions.
3. Repositories contain SQL and nothing else; they return plain records.
4. Pure domain functions (`xp`, `level`, `mastery`, `streak`) take values and return values. No database, clock or network, which is why they carry the densest unit tests.
5. API types (`graphql/types.rs`) are separate from DB records, so sensitive columns can't leak by accident (§8).

Why a monolith: one process is far cheaper to build, debug, deploy and roll back than services, and the module boundaries (each domain owns its models, SQL and rules) mean any module can be extracted later along a line that already exists.

### Module responsibilities

| Module | Owns (tables) | Responsibility |
|---|---|---|
| `user` + `auth` | `users`, `roles`, `user_roles` | registration, login, refresh, roles, Argon2id, JWT |
| `curriculum` | `grades`, `subjects`, `grade_subjects`, `topics`, `concepts` | the curriculum tree |
| `question` | `questions`, `question_options` | question bank and validation of option sets |
| `quiz` | `quizzes`, `quiz_questions`, `quiz_attempts`, `quiz_answers`, `daily_usage` | catalogue + attempt lifecycle + scoring orchestration |
| `learning` | `learner_mastery`, `learner_streaks` | mastery and streak rules + persistence |
| `gamification` | `xp_transactions` | XP rules, levels, ledger |
| `dashboard` | (none) | read-model joining the above for the home screen |

## 4. Request lifecycle

```text
HTTP request
  → SetRequestId → PropagateRequestId → CORS → BodyLimit(1 MB) → Timeout(30 s) → Trace
  → authenticate(): valid access token → AuthUser{id, roles} in request data; otherwise anonymous
  → async-graphql: parse → validate → depth ≤ 10 → complexity ≤ 300
  → resolver: guard (require_auth / require_admin) → parse IDs → call ONE service method
  → service: validate input → open transaction if state changes → repositories → commit
  → AppError → ApiError with extensions.code   |   result → API type → JSON
```

An invalid or expired token means **anonymous**, not an HTTP 401. `login`, `register` and `refreshToken` must keep working with a stale token, and protected resolvers answer with a GraphQL `UNAUTHENTICATED` error, which clients already handle uniformly.

## 5. The core flow: quiz attempt lifecycle

```text
 startQuiz ─────────────► answerQuestion (×N) ─────────────► submitQuiz
 │                        │                                  │
 │ tx:                    │ tx (attempt row FOR UPDATE):     │ tx (attempt row FOR UPDATE):
 │  close expired attempt │  owner? in_progress? not expired?│  owner?  already submitted? → return stored result
 │  resume existing?      │  question ∈ quiz?                │  score = Σ points_awarded / Σ quiz points
 │  claim daily slot      │  option ∈ question?              │  XP ledger rows (idempotent) + users.total_xp/level
 │  INSERT attempt        │  INSERT answer (final)           │  mastery per concept (locked in sorted order)
 │   ON CONFLICT DO NOTHING│  answered_questions += 1        │  streak (locked row)
 │                        │  daily_usage.questions += 1      │  write result_summary snapshot, status=submitted
 ▼                        ▼                                  ▼
 attempt                  feedback: isCorrect,               QuizResult: score, XP breakdown, level,
                          correctOptionId, explanation       streak, mastery before/after, per-question review
```

### Why answers are final and feedback is immediate

Immediate "you were right/wrong + explanation" is the most motivating loop for a learning game. It's only safe if a learner can't use the feedback to change earlier answers, so each question can be answered once per attempt (a DB `UNIQUE` constraint). The answer key is still never sent *before* an answer or *before* submission.

### Scoring, XP, mastery, streak

* **Score** = points earned ÷ total points of the quiz. Unanswered questions score 0.
* **XP** = 10 × correct + 25 completion + 50 perfect bonus. Ledger rows are `correct_answer`, `quiz_completed`, `perfect_quiz`, each keyed by the attempt.
* **Mastery** (per concept in the quiz): `latest` = share of that concept's questions answered correctly in this quiz; `new = old×0.7 + latest×0.3`, first observation seeded with `latest`.
* **Streak** (UTC days): same day → unchanged; next day → +1; otherwise reset to 1; `longest` never decreases.

### Time limits

Optional per quiz, with a 5-second grace for latency. After expiry `answerQuestion` is rejected; `submitQuiz` still works and scores what was answered. If a learner calls `startQuiz` on a quiz whose old attempt expired, that attempt is closed and scored first (its own transaction), then a new one begins.

## 6. Concurrency and idempotency

| Scenario | Mechanism |
|---|---|
| Double-click / two tabs call `startQuiz` | partial unique index → one in-progress attempt; loser rolls back its slot claim and returns the winner's attempt |
| Two requests pass the daily limit at once | slot claim is one atomic `INSERT … ON CONFLICT DO UPDATE … WHERE quizzes_started < limit` |
| `submitQuiz` retried after a network error | attempt row `FOR UPDATE` + status check → second call returns the stored `result_summary`, awards nothing |
| Same answer sent twice | `UNIQUE(attempt_id, question_id)` + `ON CONFLICT DO NOTHING` → `CONFLICT` |
| Two submissions touching the same concepts | mastery rows are locked in sorted-UUID order → no deadlock |
| XP awarded twice by a bug | unique index on `(user_id, event_type, reference_id)` |
| Lost XP update | user row locked (`FOR UPDATE`) while total and level are recomputed |
| Foreign attempt IDs | ownership checked in every service call; other users' attempts look like `NOT_FOUND` |

## 7. Data integrity strategy

Defence in depth: validate in the service for good error messages, **and** enforce in the schema so nothing can corrupt the data. Composite foreign keys keep the curriculum consistent (a topic can't exist for a subject the grade doesn't offer; an answer's option must belong to its question), partial unique indexes encode "at most one" rules, CHECK constraints bound every numeric. Full list: [database.md](database.md#integrity-enforced-by-the-database-itself).

## 8. Security model

| Concern | Approach |
|---|---|
| Passwords | Argon2id, per-password salt, hashed on the blocking thread-pool; 8-128 chars |
| Login enumeration | identical error for unknown email and wrong password; dummy hash verified for unknown emails to equalise timing |
| Sessions | HS256 JWT: 15-min access token + 30-day refresh token with a distinct `kind` claim (a refresh token is rejected as an access token and vice-versa); secret ≥ 32 chars enforced at boot |
| Authorisation | role guards at the resolver edge (`require_auth`, `require_admin`); roles are re-read from the DB on refresh |
| **Answer key** | learner-facing types (`LearnerQuestion`, `LearnerOption`) have **no** `isCorrect` field. Asking for one is a schema error (tested). The key appears only after an answer is final (`answerQuestion`) or after submission (`review`), and on admin-guarded types |
| Secrets in responses | `password_hash` lives only on the DB record; the API `User` type has no such field |
| Abuse | depth limit 10, complexity limit 300, body limit 1 MB, request timeout 30 s, pagination clamps, explicit CORS allow-list |
| Error hygiene | internal errors are logged with detail and returned as a generic message |
| Transport | terminate TLS at your reverse proxy / platform; DB pool supports TLS (rustls) via the `DATABASE_URL` |

### Known gaps (deliberate for the MVP; see roadmap)

* **No rate limiting or account lockout.** Put the API behind a proxy with rate limits, or add `tower-governor`, before public launch.
* **Logout is client-side only** (stateless JWT). Add a refresh-token table for server-side revocation.
* **Role changes take up to 15 minutes** to reach an already-issued access token.
* No email verification, password reset, or MFA.
* Playground and introspection are on by default for development: **disable both in production**.

## 9. Error model

Domain code returns `AppError` (`Unauthenticated`, `Forbidden`, `Validation`, `NotFound`, `Conflict`, `LimitReached`, `Internal`). Database errors are translated once at the boundary (`23505` → `Conflict`, `23503` → `Validation`, `23514` → `Validation`). The GraphQL layer converts to an error with `extensions.code`, so clients branch on codes and never on message text. Codes and client reactions: [graphql-queries.md §6](graphql-queries.md#6-errors).

## 10. Configuration, deployment, observability

* **12-factor:** all configuration from environment variables, validated at startup (fail fast with a readable message). `.env` is a dev convenience only.
* **Migrations run on boot**, so a new version needs no separate migration step. With several replicas the migrator takes a Postgres advisory lock, so only one applies them.
* **Container:** multi-stage Dockerfile, non-root user, `HEALTHCHECK` on `/health`. Kubernetes: liveness → `/health`, readiness → `/ready`.
* **Graceful shutdown** on SIGTERM/Ctrl-C: stops accepting connections and drains in-flight requests.
* **Logging:** `tracing` with env-filter; `LOG_FORMAT=json` for log pipelines; every request carries an `x-request-id` header (generated if absent, echoed back).
* **Horizontal scale:** the service is stateless (no in-process sessions/cache), so run N replicas behind a load balancer; the database is the only shared state.

## 11. Testing strategy

| Layer | What | Where |
|---|---|---|
| Unit (36) | pure rules (XP, levels, mastery, streak), JWT, password hashing, validators, option-set rules, time-limit maths | `#[cfg(test)]` beside the code |
| Integration (4) | the whole learner journey, admin rules, tokens/refresh, HTTP auth, probes, depth limit, on a **fresh migrated PostgreSQL per test** (`#[sqlx::test]`) | `tests/api_flow.rs`, `tests/http.rs` |
| Docs (2) | every operation in the cookbook validates against the schema; `docs/schema.graphql` is current | `tests/docs.rs` |
| Smoke | the real binary over HTTP with curl + jq | `scripts/smoke.sh` |

The integration suite asserts the security-critical behaviour explicitly: learners cannot query `isCorrect`, other users' attempts are `NOT_FOUND`, submit is idempotent, the daily limit holds, answers are final.

## 12. Evolution path

The design's seams for the things intentionally not built yet:

| Later capability | Where it plugs in |
|---|---|
| **AI tutor / question generation (Ollama, RAG)** | new `ai` module behind a trait, called from admin authoring (draft questions land as `is_published = false`) and a new `tutor` resolver; concepts are already the unit of mastery |
| **SurrealDB/graph layer** | concept prerequisites/relationships as a read-side projection fed from `concepts` + `learner_mastery`; the learner/quiz domain doesn't change |
| **Events (NATS)** | `finalize()` in `quiz/service.rs` is the single place where a "quiz submitted" fact is produced: publish it there (outbox table first if delivery must be guaranteed) |
| **Redis** | cache `grades/subjects/topics` reads; add rate-limit and refresh-token deny-list |
| **Automatic subscription rebilling** | the current Paystack flow sells renewable one-month entitlements; add a Paystack plan/authorization flow and handle recurring-charge webhooks for automatic renewals |
| **Custom leaderboard windows** | extend the existing today/week/overall `leaderboard` periods with a dated read model over `xp_transactions`; no change to the write path |
| **Adaptive learning** | replace the fixed EWMA in `learning::mastery` behind the same function signature; add spaced-repetition scheduling using `learner_mastery.last_attempted_at` |
| **Per-user timezone for streaks** | add `users.timezone`; `streak::record_activity` already takes the date as a parameter |
| **Extract a service** | `quiz` + `learning` + `gamification` are the natural first split; they talk through services, not shared SQL |

## 13. Trade-offs and limitations to know about

* **Content is create/publish only.** There is no update, unpublish or delete for questions and quizzes yet (an admin edits by creating a new one). Add it before real content work: mind that editing a question used in submitted attempts should version it rather than mutate it.
* **Days are UTC.** Learners far from UTC see the streak/daily-limit day roll over at an odd local hour (UTC+3 → 03:00). Fixed by the per-user timezone item above.
* **Premium is monthly but manually renewed.** Verified Paystack payments extend access by one month; automatic recurring card charges are not enabled yet.
* **No option shuffling** and **no question pool sampling**; every attempt sees the same questions in the same order.
* **Runtime-checked SQL** (`sqlx::query_as`, not the compile-time macros) so the project builds without a live database; correctness is covered by the integration tests instead (ADR-002).
* Lists are paginated with `limit/offset`; switch to keyset pagination if a table grows into the millions.

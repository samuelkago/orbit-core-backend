# Architecture Decision Records

Short records of the non-obvious choices, so future-you knows *why*. Newest decisions go at the bottom.

## ADR-001: Modular monolith, single PostgreSQL

**Context:** weekend MVP; the goal is validating learner engagement, not scale.
**Decision:** one Rust binary, one PostgreSQL database, domain modules with private models/SQL/rules.
**Consequences:** fast to build and deploy; transactions span domains (quiz submit updates XP, mastery and streak atomically), which would be hard across services. Extraction later follows existing module lines.

## ADR-002: Runtime-checked SQLx queries (`query_as`), not compile-time macros

**Context:** `sqlx::query!` needs a live database (or a committed `.sqlx` cache) at compile time.
**Decision:** use `query_as::<_, T>` with `FromRow`; embed migrations with `sqlx::migrate!`.
**Consequences:** `cargo build` works on a clean machine and in Docker with no database. The cost, SQL/type mistakes surface at runtime, is paid down by integration tests that run every query against real PostgreSQL. `NUMERIC` columns are read/written through explicit `::float8` casts.

## ADR-003: API types are separate from database records

**Decision:** `graphql/types.rs` defines every output type; records never implement `SimpleObject`.
**Consequences:** some mapping boilerplate, but `password_hash` and `is_correct` cannot be exposed by adding a derive. Learner-facing question types structurally lack the answer key.

## ADR-004: Stateless JWT (access + refresh), HS256

**Decision:** 15-min access token carrying roles, 30-day refresh token; refresh re-reads roles and status from the DB.
**Consequences:** no session store needed; `logout` can't revoke server-side and role changes lag ≤ 15 min. Upgrade path: refresh-token table (revocation, rotation) and/or asymmetric keys.

## ADR-005: Answers are final; feedback is immediate

**Decision:** one answer per question per attempt; `answerQuestion` returns correctness, the correct option and the explanation.
**Consequences:** the best learning loop and no cheating via feedback, enforced by a `UNIQUE` constraint. Answer-changing "review before submit" UX is not supported.

## ADR-006: Snapshot the result at submission (`result_summary` JSONB)

**Decision:** store XP breakdown, level change, streak and mastery before/after on the attempt.
**Consequences:** `quizResult` and idempotent `submitQuiz` return exactly what the learner saw, even after rules change. Mild denormalisation, immutable after write.

## ADR-007: Mastery = exponentially weighted average, first observation seeded

**Decision:** `new = old × 0.7 + latest × 0.3`; with no history, `new = latest`.
**Consequences:** damped against one-off swings. Seeding differs from the spec's implied `old = 0` (which would cap a first perfect quiz at 30%). Isolated in `learning::mastery` for easy replacement.

## ADR-008: Dates and limits are UTC

**Decision:** streak days, daily limits and "today" stats use UTC calendar days, computed in Rust and passed as parameters (not `CURRENT_DATE`).
**Consequences:** deterministic and testable; learners far from UTC see an off-hour rollover. Fix: `users.timezone` (no rule changes needed, dates are already parameters).

## ADR-009: GraphQL `ID` for identifiers

**Decision:** expose UUIDs as `ID`, parse to `Uuid` in resolvers with a `BAD_USER_INPUT` error for malformed values.
**Consequences:** matches the original spec's `ID!` signatures so a client written against it works unchanged; slightly less type-safety than a custom `UUID` scalar.

## ADR-010: Database-enforced invariants

**Decision:** composite FKs, partial unique indexes and CHECKs for every rule that can be expressed there.
**Consequences:** data can't be corrupted by an application bug or ad-hoc SQL; concurrency rules (one active attempt, one answer, one XP award) are race-free because the database decides.

## ADR-011: Errors carry stable codes; internals stay internal

**Decision:** `extensions.code` on every domain error; database/internal failures are logged and returned as a generic message.
**Consequences:** clients branch on codes; no information leakage. Schema-level errors (unknown field, depth) have no code by design.

---

## Deviations from the original weekend specification

Everything in the source document is implemented unless listed here.

| Spec | This implementation | Why |
|---|---|---|
| "14 tables" (list of 17) | **18 tables** (adds `grade_subjects`, which the spec defines in §6 but didn't count) | matches the spec's own DDL |
| `quiz_attempts` columns | + `result_summary JSONB` | ADR-006 |
| Mastery starts at `old = 0` | first observation seeded with latest | ADR-007 |
| `me: User` | nullable; `null` when anonymous | lets clients probe the session without an error |
| `AuthPayload{accessToken, refreshToken, user}` | + `expiresIn`; + `refreshToken` mutation | JWT refresh needs an endpoint |
| Query/mutation list | **+** `concepts`, `quizAttempt`, `quizResult`, `adminQuestions`, `adminQuestion`, `adminQuizzes`, `createGrade`, `createSubject`, `assignSubjectToGrade`, `createTopic`, `createConcept`, `createQuestion`, `publishQuestion`, `createQuiz`, `publishQuiz` | the spec's admin/schedule sections require them |
| `answerQuestion` returns `AnswerResult` | returns correctness + correct option + explanation + points | immediate feedback (ADR-005) |
| XP "daily_goal +30" listed as an example | not implemented | not part of the MVP scoring rules (§24) |
| XP per correct answer | fixed +10 (independent of `questions.points`) | matches §24; points drive the *score*, XP drives gamification |
| Curriculum reads | require sign-in | avoids anonymous scraping; trivial to relax |
| Next.js frontend | **not included** | this deliverable is the GraphQL API; `docs/graphql-queries.md` is the client contract |
| Redis/NATS/AI/payments | not built | spec §39 |

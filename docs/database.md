# Database Design

PostgreSQL 16 · migrations in [`../migrations`](../migrations) (embedded in the binary, applied on boot via `sqlx::migrate!`) ·
18 tables · UUID primary keys (`gen_random_uuid()`, built in since PG 13).

## Entity relationships

```text
                              ┌──────────┐        ┌────────────┐
                              │  roles   │◄───────│ user_roles │───────┐
                              └──────────┘        └────────────┘       │
                                                                       ▼
 ┌────────┐   ┌────────────────┐   ┌──────────┐      ┌───────────────────────────┐
 │ grades │◄──│ grade_subjects │──►│ subjects │      │          users            │
 └───┬────┘   └───────┬────────┘   └────┬─────┘      │ total_xp · current_level  │
     │                │ (composite FK)  │            └─┬────────┬───────────┬────┘
     │      ┌─────────▼─────────┐       │              │        │           │
     └─────►│      topics       │◄──────┘              │        │           │
            └────┬─────────┬────┘                      │        │           │
                 │         │(composite FK)             │        │           │
        ┌────────▼───┐  ┌──▼───────────┐               │        │           │
        │  concepts  │  │   quizzes    │               │        │           │
        └──┬────┬────┘  └──┬───────┬───┘               │        │           │
           │    │          │       │                   │        │           │
           │ ┌──▼──────────▼──┐ ┌──▼─────────────┐ ┌───▼──────┐ │   ┌───────▼───────┐
           │ │   questions    │◄┤ quiz_questions │ │ quiz_    │ │   │ xp_           │
           │ └───────┬────────┘ └────────────────┘ │ attempts │◄┘   │ transactions  │
           │         │                             └───┬──────┘     └───────────────┘
           │ ┌───────▼────────┐                        │
           │ │question_options│◄──(composite FK)───┐   │      ┌──────────────────┐
           │ └────────────────┘                    └───┴──────│   quiz_answers   │
           │                                                  └──────────────────┘
           │        ┌─────────────────┐   ┌─────────────────┐   ┌─────────────┐
           └───────►│ learner_mastery │   │ learner_streaks │   │ daily_usage │   (all keyed by user)
                    └─────────────────┘   └─────────────────┘   └─────────────┘
```

## Tables by migration

| Migration | Tables | Notes |
|---|---|---|
| `0001_users_roles` | `users`, `roles`, `user_roles` | `set_updated_at()` trigger function; seeds roles `learner`, `admin` |
| `0002_curriculum` | `grades`, `subjects`, `grade_subjects`, `topics`, `concepts` | tree: grade → subject → topic → concept |
| `0003_questions_quizzes` | `questions`, `question_options`, `quizzes`, `quiz_questions` | |
| `0004_attempts` | `quiz_attempts`, `quiz_answers` | `result_summary` JSONB snapshot |
| `0005_learning_gamification` | `learner_mastery`, `xp_transactions`, `learner_streaks`, `daily_usage` | |
| `0011_monthly_subscriptions` | monthly expiry on `users`; entitlement window on `payments` | existing Premium users receive one month during migration |
| `0022_archive_existing_quizzes` | `quizzes.archived_at` | preserves attempts while removing placeholder quizzes from learner discovery |
| `0023_align_all_kicd_subject_mappings` | `grade_subjects.is_active` | installs KICD-aligned mappings; legacy links remain inactive for foreign-key history |
| `0024_complete_kicd_subject_mappings` | (data only) | immutable follow-up that completes canonical subjects and rebuilds active mappings |
| `0006_reference_data` | (data only) | Grades 1-6, subjects Mathematics/English/Science, all linked |

## Integrity enforced by the database itself

The application validates too, but these hold even if a bug or a manual SQL session bypasses it.

| Guarantee | Mechanism |
|---|---|
| Emails / usernames are stored lower-case | `CHECK (email = lower(email))` |
| A topic exists only for a subject offered in that grade | composite FK `topics(grade_id, subject_id) → grade_subjects` |
| A quiz's topic matches the quiz's grade & subject | composite FK `quizzes(topic_id, grade_id, subject_id) → topics(id, grade_id, subject_id)` |
| An answer's chosen option belongs to the answered question | composite FK `quiz_answers(selected_option_id, question_id) → question_options(id, question_id)` |
| At most one correct option per question | partial unique index `question_options(question_id) WHERE is_correct` |
| One answer per question per attempt (answers are final) | `UNIQUE (attempt_id, question_id)` |
| One in-progress attempt per learner per quiz (race-free resume) | partial unique index `quiz_attempts(user_id, quiz_id) WHERE status = 'in_progress'` |
| The same XP event is never awarded twice for one attempt | partial unique index `xp_transactions(user_id, event_type, reference_id)` |
| Stable question order in a quiz | `UNIQUE (quiz_id, question_order)` |
| Sane numeric ranges | CHECKs: XP ≥ 0, level ≥ 1, percentage 0-100, mastery 0-100, answered ≤ total, points > 0, pass % 0-100, `longest_streak ≥ current_streak` |
| Enumerated values | CHECKs on `status`, `difficulty`, `question_type` |
| `updated_at` is always correct | `BEFORE UPDATE` trigger on users, questions, quizzes, learner_mastery, learner_streaks |

## Design notes

* **XP is a ledger.** `xp_transactions` is append-only history; `users.total_xp` is a denormalised running total updated in the same transaction (rows locked with `SELECT … FOR UPDATE`).
* **`quiz_attempts.result_summary`** (JSONB) freezes what the learner saw at submission: XP breakdown, level before/after, streak, mastery before/after per concept. That makes `quizResult` reproducible even after the mastery formula changes.
* **`learner_mastery` counters are question-level**: `attempts` = questions answered for that concept, not quizzes taken.
* **`daily_usage`** holds per-UTC-day counters; the free-quiz limit is enforced by one atomic `INSERT … ON CONFLICT DO UPDATE … WHERE quizzes_started < limit`.
* **Numerics** use `NUMERIC(5,2)` for percentages/mastery. SQLx reads them as `float8` through explicit `::float8` casts (no decimal crate needed at this precision).
* **Deletes:** learner *progress* tables (`learner_mastery`, `xp_transactions`, `learner_streaks`, `daily_usage`, `user_roles`) cascade from `users`. `quiz_attempts` deliberately does **not**, so deleting a user who has learning history is blocked until an explicit erasure/anonymisation procedure exists (roadmap). Curriculum and question tables never cascade into learner data, so history survives content changes.

## Indexes (why each exists)

| Index | Serves |
|---|---|
| `topics UNIQUE (grade_id, subject_id, name)` | listing topics for a grade+subject |
| `idx_quizzes_browse (grade_id, subject_id, is_published)` | quiz list screen |
| `idx_questions_concept`, `idx_questions_published` | admin question filtering |
| `idx_quiz_questions_question` | reverse lookup: which quizzes use a question |
| `idx_quiz_attempts_user_started (user_id, started_at DESC)` | "continue learning", history |
| `idx_xp_transactions_user_time` | XP history |
| `idx_learner_mastery_concept` | analytics by concept |
| `idx_quiz_answers_answered_at` | "today's learning" stats |

## Migration workflow

1. Add `migrations/NNNN_description.sql` (next number, never edit an applied file).
2. `make run` (or restart the container): pending migrations apply on boot, tracked in `_sqlx_migrations`.
3. `cargo test` creates a fresh database per test and applies all migrations, so a broken migration fails CI immediately.
4. Migrations are **forward-only**. For a destructive change use expand → migrate → contract across releases.

## Demo data

`seeds/demo_grade4_math.sql` (idempotent, deterministic UUIDs): Grade 4 Mathematics, 3 topics (Numbers, Fractions, Geometry), 10 concepts, 50 published questions, 5 published quizzes of 10 questions each. Regenerate with `python3 scripts/gen_seed.py > seeds/demo_grade4_math.sql`.

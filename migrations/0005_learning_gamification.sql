-- 0005: mastery, XP ledger, streaks, daily usage

CREATE TABLE learner_mastery (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id            UUID NOT NULL REFERENCES users(id)    ON DELETE CASCADE,
    concept_id         UUID NOT NULL REFERENCES concepts(id) ON DELETE CASCADE,

    mastery_score      NUMERIC(5,2) NOT NULL DEFAULT 0,

    -- Question-level counters (not quiz-level).
    attempts           INT NOT NULL DEFAULT 0,
    correct_attempts   INT NOT NULL DEFAULT 0,
    incorrect_attempts INT NOT NULL DEFAULT 0,

    last_score         NUMERIC(5,2),
    best_score         NUMERIC(5,2),
    last_attempted_at  TIMESTAMPTZ,

    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE (user_id, concept_id),
    CONSTRAINT mastery_score_range CHECK (mastery_score BETWEEN 0 AND 100)
);

CREATE INDEX idx_learner_mastery_concept ON learner_mastery (concept_id);

CREATE TRIGGER trg_learner_mastery_updated_at
    BEFORE UPDATE ON learner_mastery
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Append-only XP ledger. users.total_xp is a denormalised running total.
CREATE TABLE xp_transactions (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    event_type   VARCHAR(50) NOT NULL,
    reference_id UUID,
    amount       INT NOT NULL,
    description  TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_xp_transactions_user_time ON xp_transactions (user_id, created_at DESC);

-- Idempotency: the same event can never be awarded twice for the same reference
-- (e.g. 'quiz_completed' for one attempt).
CREATE UNIQUE INDEX uq_xp_event_once_per_reference
    ON xp_transactions (user_id, event_type, reference_id) WHERE reference_id IS NOT NULL;

CREATE TABLE learner_streaks (
    user_id            UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    current_streak     INT NOT NULL DEFAULT 0,
    longest_streak     INT NOT NULL DEFAULT 0,
    last_activity_date DATE,
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT streak_non_negative CHECK (current_streak >= 0 AND longest_streak >= current_streak)
);

CREATE TRIGGER trg_learner_streaks_updated_at
    BEFORE UPDATE ON learner_streaks
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Per-day counters used to enforce the free-tier quiz limit. Dates are UTC.
CREATE TABLE daily_usage (
    user_id            UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    usage_date         DATE NOT NULL,
    quizzes_started    INT NOT NULL DEFAULT 0,
    questions_answered INT NOT NULL DEFAULT 0,

    PRIMARY KEY (user_id, usage_date)
);

-- 0004: quiz attempts and answers

CREATE TABLE quiz_attempts (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    quiz_id            UUID NOT NULL REFERENCES quizzes(id),
    user_id            UUID NOT NULL REFERENCES users(id),

    status             VARCHAR(30) NOT NULL DEFAULT 'in_progress',
    started_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    submitted_at       TIMESTAMPTZ,

    total_questions    INT NOT NULL DEFAULT 0,
    answered_questions INT NOT NULL DEFAULT 0,
    correct_answers    INT NOT NULL DEFAULT 0,
    score              INT NOT NULL DEFAULT 0,
    percentage         NUMERIC(5,2) NOT NULL DEFAULT 0,
    earned_xp          INT NOT NULL DEFAULT 0,
    time_spent_seconds INT NOT NULL DEFAULT 0,

    -- Immutable snapshot written at submission (XP breakdown, mastery before/after,
    -- level, streak). Makes `quizResult` reproducible and `submitQuiz` idempotent.
    result_summary     JSONB,

    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT attempts_status_valid     CHECK (status IN ('in_progress', 'submitted')),
    CONSTRAINT attempts_answered_bounds  CHECK (answered_questions BETWEEN 0 AND total_questions),
    CONSTRAINT attempts_correct_bounds   CHECK (correct_answers BETWEEN 0 AND total_questions),
    CONSTRAINT attempts_percentage_range CHECK (percentage BETWEEN 0 AND 100)
);

-- A learner can only have ONE in-progress attempt per quiz. This makes
-- "resume instead of duplicate" race-free (double clicks, two tabs).
CREATE UNIQUE INDEX uq_quiz_attempts_one_active
    ON quiz_attempts (user_id, quiz_id) WHERE status = 'in_progress';

CREATE INDEX idx_quiz_attempts_user_started ON quiz_attempts (user_id, started_at DESC);
CREATE INDEX idx_quiz_attempts_quiz         ON quiz_attempts (quiz_id);

CREATE TABLE quiz_answers (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    attempt_id         UUID NOT NULL REFERENCES quiz_attempts(id) ON DELETE CASCADE,
    question_id        UUID NOT NULL REFERENCES questions(id),
    selected_option_id UUID,
    is_correct         BOOLEAN,
    points_awarded     INT NOT NULL DEFAULT 0,
    time_spent_seconds INT,
    answered_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    -- One answer per question per attempt. Answers are immutable once given.
    UNIQUE (attempt_id, question_id),

    -- The selected option must belong to the answered question.
    FOREIGN KEY (selected_option_id, question_id)
        REFERENCES question_options (id, question_id),

    CONSTRAINT answers_points_non_negative CHECK (points_awarded >= 0),
    CONSTRAINT answers_time_non_negative   CHECK (time_spent_seconds IS NULL OR time_spent_seconds >= 0)
);

CREATE INDEX idx_quiz_answers_answered_at ON quiz_answers (answered_at);

-- 0003: question bank and quizzes

CREATE TABLE questions (
    id                     UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    concept_id             UUID NOT NULL REFERENCES concepts(id),
    question_text          TEXT NOT NULL,
    question_type          VARCHAR(30) NOT NULL DEFAULT 'multiple_choice',
    difficulty             VARCHAR(20) NOT NULL DEFAULT 'medium',
    explanation            TEXT,
    points                 INT NOT NULL DEFAULT 10,
    estimated_time_seconds INT,
    is_published           BOOLEAN NOT NULL DEFAULT FALSE,
    created_by             UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT questions_type_valid       CHECK (question_type IN ('multiple_choice')),
    CONSTRAINT questions_difficulty_valid CHECK (difficulty IN ('easy', 'medium', 'hard')),
    CONSTRAINT questions_points_positive  CHECK (points > 0),
    CONSTRAINT questions_time_positive    CHECK (estimated_time_seconds IS NULL OR estimated_time_seconds > 0)
);

CREATE INDEX idx_questions_concept ON questions (concept_id);
CREATE INDEX idx_questions_published ON questions (is_published);

CREATE TRIGGER trg_questions_updated_at
    BEFORE UPDATE ON questions
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE question_options (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    question_id  UUID NOT NULL REFERENCES questions(id) ON DELETE CASCADE,
    option_text  TEXT NOT NULL,
    option_order INT NOT NULL,
    is_correct   BOOLEAN NOT NULL DEFAULT FALSE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE (question_id, option_order),

    -- Target for quiz_answers' composite FK: an answer's option must belong to its question.
    UNIQUE (id, question_id)
);

-- At most one correct option per question (the service also requires exactly one).
CREATE UNIQUE INDEX uq_question_options_one_correct
    ON question_options (question_id) WHERE is_correct;

CREATE TABLE quizzes (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    title              VARCHAR(255) NOT NULL,
    description        TEXT,
    grade_id           UUID NOT NULL REFERENCES grades(id),
    subject_id         UUID NOT NULL REFERENCES subjects(id),
    topic_id           UUID,
    difficulty         VARCHAR(20) NOT NULL DEFAULT 'medium',
    is_free            BOOLEAN NOT NULL DEFAULT TRUE,
    time_limit_seconds INT,
    pass_percentage    INT NOT NULL DEFAULT 50,
    is_published       BOOLEAN NOT NULL DEFAULT FALSE,
    created_by         UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT quizzes_difficulty_valid CHECK (difficulty IN ('easy', 'medium', 'hard')),
    CONSTRAINT quizzes_pass_pct_valid   CHECK (pass_percentage BETWEEN 0 AND 100),
    CONSTRAINT quizzes_time_limit_valid CHECK (time_limit_seconds IS NULL OR time_limit_seconds > 0),

    FOREIGN KEY (grade_id, subject_id) REFERENCES grade_subjects (grade_id, subject_id),
    -- When a topic is set it must belong to the same grade + subject (skipped when NULL).
    FOREIGN KEY (topic_id, grade_id, subject_id) REFERENCES topics (id, grade_id, subject_id)
);

CREATE INDEX idx_quizzes_browse ON quizzes (grade_id, subject_id, is_published);
CREATE INDEX idx_quizzes_topic  ON quizzes (topic_id);

CREATE TRIGGER trg_quizzes_updated_at
    BEFORE UPDATE ON quizzes
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE quiz_questions (
    quiz_id        UUID NOT NULL REFERENCES quizzes(id) ON DELETE CASCADE,
    question_id    UUID NOT NULL REFERENCES questions(id),
    question_order INT NOT NULL,
    points         INT NOT NULL DEFAULT 10,

    PRIMARY KEY (quiz_id, question_id),
    UNIQUE (quiz_id, question_order),
    CONSTRAINT quiz_questions_points_positive CHECK (points > 0)
);

CREATE INDEX idx_quiz_questions_question ON quiz_questions (question_id);

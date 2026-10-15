-- 0025: AI-generated quiz drafts awaiting human review.
--
-- Drafts live in their own tables so unreviewed AI output can never reach learners.
-- Approving a draft publishes it (topics, concepts, questions, quiz) in one transaction.

CREATE TABLE quiz_drafts (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    batch_id          UUID,
    -- Hash of grade + subject + title + question texts: makes ingestion idempotent.
    content_hash      VARCHAR(64) NOT NULL UNIQUE,

    grade_id          UUID NOT NULL REFERENCES grades(id),
    subject_id        UUID NOT NULL REFERENCES subjects(id),
    strand            VARCHAR(200) NOT NULL,
    sub_strand        VARCHAR(200),

    title             VARCHAR(255) NOT NULL,
    description       TEXT,
    difficulty        VARCHAR(20) NOT NULL DEFAULT 'medium',

    status            VARCHAR(20) NOT NULL DEFAULT 'pending_review',
    -- Model name/version, prompt version, timings, source documents.
    generator         JSONB NOT NULL DEFAULT '{}'::jsonb,

    reviewer_id       UUID REFERENCES users(id) ON DELETE SET NULL,
    reviewer_notes    TEXT,
    reviewed_at       TIMESTAMPTZ,
    published_quiz_id UUID REFERENCES quizzes(id) ON DELETE SET NULL,

    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT quiz_drafts_status_valid
        CHECK (status IN ('pending_review', 'approved', 'rejected', 'needs_edit')),
    CONSTRAINT quiz_drafts_difficulty_valid
        CHECK (difficulty IN ('easy', 'medium', 'hard')),
    FOREIGN KEY (grade_id, subject_id) REFERENCES grade_subjects (grade_id, subject_id)
);

CREATE INDEX idx_quiz_drafts_queue ON quiz_drafts (status, created_at DESC);
CREATE INDEX idx_quiz_drafts_scope ON quiz_drafts (grade_id, subject_id);

CREATE TRIGGER trg_quiz_drafts_updated_at
    BEFORE UPDATE ON quiz_drafts
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE quiz_draft_questions (
    id                   UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    draft_id             UUID NOT NULL REFERENCES quiz_drafts(id) ON DELETE CASCADE,
    position             INT  NOT NULL,

    question_text        TEXT NOT NULL,
    -- JSON array of option strings; `correct_index` points into it.
    options              JSONB NOT NULL,
    correct_index        INT  NOT NULL,
    explanation          TEXT,
    hint                 TEXT,
    difficulty           VARCHAR(20) NOT NULL DEFAULT 'medium',
    bloom_level          VARCHAR(30),
    learning_outcome_ref TEXT,
    concept_name         VARCHAR(200),
    -- [{chunk_id, source_key, page}] used for grounding and for coaching.
    source_refs          JSONB NOT NULL DEFAULT '[]'::jsonb,
    -- {schema_valid, grounded_score, duplicate_flag, answer_key_consistent, ...}
    checks               JSONB NOT NULL DEFAULT '{}'::jsonb,
    -- Reviewer removed this question from the quiz.
    excluded             BOOLEAN NOT NULL DEFAULT FALSE,

    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE (draft_id, position),
    CONSTRAINT draft_questions_difficulty_valid CHECK (difficulty IN ('easy', 'medium', 'hard')),
    CONSTRAINT draft_questions_correct_index CHECK (correct_index >= 0)
);

CREATE TRIGGER trg_quiz_draft_questions_updated_at
    BEFORE UPDATE ON quiz_draft_questions
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Audit trail of every status change.
CREATE TABLE quiz_draft_events (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    draft_id    UUID NOT NULL REFERENCES quiz_drafts(id) ON DELETE CASCADE,
    from_status VARCHAR(20),
    to_status   VARCHAR(20) NOT NULL,
    actor_id    UUID REFERENCES users(id) ON DELETE SET NULL,
    note        TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_quiz_draft_events_draft ON quiz_draft_events (draft_id, created_at);

-- AI quizzes are flagged so they can be told apart from hand-authored ones.
ALTER TABLE quizzes ADD COLUMN ai_generated BOOLEAN NOT NULL DEFAULT FALSE;

-- Personalised feedback for a submitted quiz attempt.
--
-- A rule-based version is written immediately (always available, no external
-- dependency). When the forge coaching service is configured it is upgraded
-- asynchronously to an AI-written version: `source` flips to 'ai'.

CREATE TABLE attempt_coaching (
    attempt_id  UUID PRIMARY KEY REFERENCES quiz_attempts(id) ON DELETE CASCADE,
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    source      VARCHAR(10) NOT NULL DEFAULT 'rules',
    ai_status   VARCHAR(10) NOT NULL DEFAULT 'none',
    content     JSONB NOT NULL,
    model       TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT attempt_coaching_source_valid CHECK (source IN ('rules', 'ai')),
    CONSTRAINT attempt_coaching_ai_status_valid CHECK (ai_status IN ('none', 'pending', 'ready', 'failed'))
);

CREATE INDEX idx_attempt_coaching_user ON attempt_coaching (user_id, created_at DESC);

-- Curated Markdown notes for the AI quiz service. Never appear in the learner shop.
-- Files live in S3 under forge/{grade_code}/{subject_code}/… and are indexed by orbit-forge.

CREATE TABLE forge_documents (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    title           TEXT NOT NULL,
    grade_id        UUID NOT NULL REFERENCES grades(id) ON DELETE RESTRICT,
    subject_id      UUID NOT NULL REFERENCES subjects(id) ON DELETE RESTRICT,
    grade_code      VARCHAR(20) NOT NULL,
    subject_code    VARCHAR(20) NOT NULL,
    object_key      TEXT NOT NULL UNIQUE,
    file_name       TEXT NOT NULL,
    size_bytes      BIGINT NOT NULL CHECK (size_bytes > 0 AND size_bytes <= 5 * 1024 * 1024),
    uploaded_by     UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at      TIMESTAMPTZ,
    CONSTRAINT forge_documents_title_len CHECK (char_length(title) BETWEEN 1 AND 200),
    CONSTRAINT forge_documents_key_prefix CHECK (object_key LIKE 'forge/%')
);

CREATE INDEX idx_forge_documents_active ON forge_documents (created_at DESC) WHERE deleted_at IS NULL;
CREATE INDEX idx_forge_documents_grade_subject ON forge_documents (grade_id, subject_id) WHERE deleted_at IS NULL;

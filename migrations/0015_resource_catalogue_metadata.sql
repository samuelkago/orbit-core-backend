ALTER TABLE learning_resources
    ADD COLUMN IF NOT EXISTS academic_year SMALLINT NOT NULL DEFAULT 2026,
    ADD COLUMN IF NOT EXISTS school_term SMALLINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS resource_type VARCHAR(40) NOT NULL DEFAULT 'revision_pack';

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint
        WHERE conname = 'learning_resources_year_check'
          AND conrelid = 'learning_resources'::regclass
    ) THEN
        ALTER TABLE learning_resources
            ADD CONSTRAINT learning_resources_year_check CHECK (academic_year BETWEEN 2000 AND 2100);
    END IF;

    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint
        WHERE conname = 'learning_resources_term_check'
          AND conrelid = 'learning_resources'::regclass
    ) THEN
        ALTER TABLE learning_resources
            ADD CONSTRAINT learning_resources_term_check CHECK (school_term BETWEEN 0 AND 3);
    END IF;

    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint
        WHERE conname = 'learning_resources_type_check'
          AND conrelid = 'learning_resources'::regclass
    ) THEN
        ALTER TABLE learning_resources
            ADD CONSTRAINT learning_resources_type_check CHECK (resource_type IN ('revision_pack', 'past_paper', 'notes', 'worksheet', 'assessment', 'marking_scheme'));
    END IF;
END
$$;

CREATE INDEX IF NOT EXISTS idx_learning_resources_catalogue
    ON learning_resources (grade_id, subject_id, academic_year DESC, school_term, resource_type)
    WHERE is_published = TRUE;

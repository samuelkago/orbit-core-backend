-- Supports the public exam-paper catalogue as it grows beyond hundreds of files.
CREATE INDEX IF NOT EXISTS idx_learning_resources_catalogue_filters
    ON learning_resources (grade_id, subject_id, academic_year DESC, school_term, resource_type)
    WHERE is_published = TRUE;

CREATE INDEX IF NOT EXISTS idx_learning_resources_published_recent
    ON learning_resources (academic_year DESC, created_at DESC)
    WHERE is_published = TRUE;

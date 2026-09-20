-- Learner curriculum scope. Keeping this server-side prevents clients from
-- accidentally loading an entire catalogue as grades and subjects grow.
CREATE TABLE learner_profiles (
    user_id              UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    grade_id             UUID NOT NULL REFERENCES grades(id),
    onboarding_completed BOOLEAN NOT NULL DEFAULT FALSE,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TRIGGER trg_learner_profiles_updated_at
    BEFORE UPDATE ON learner_profiles
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE learner_subjects (
    user_id    UUID NOT NULL REFERENCES learner_profiles(user_id) ON DELETE CASCADE,
    subject_id UUID NOT NULL REFERENCES subjects(id),
    PRIMARY KEY (user_id, subject_id)
);

CREATE INDEX idx_learner_profiles_grade ON learner_profiles (grade_id);
CREATE INDEX idx_learner_subjects_subject ON learner_subjects (subject_id);

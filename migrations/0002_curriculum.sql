-- 0002: curriculum tree  Grade -> Subject -> Topic -> Concept

CREATE TABLE grades (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name         VARCHAR(100) NOT NULL,
    code         VARCHAR(50)  NOT NULL UNIQUE,
    level_number INT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE subjects (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        VARCHAR(100) NOT NULL,
    code        VARCHAR(50)  NOT NULL UNIQUE,
    description TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Which subjects are offered in which grade.
CREATE TABLE grade_subjects (
    grade_id   UUID NOT NULL REFERENCES grades(id)   ON DELETE CASCADE,
    subject_id UUID NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    PRIMARY KEY (grade_id, subject_id)
);

CREATE INDEX idx_grade_subjects_subject ON grade_subjects (subject_id);

CREATE TABLE topics (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    grade_id    UUID NOT NULL REFERENCES grades(id),
    subject_id  UUID NOT NULL REFERENCES subjects(id),
    name        VARCHAR(200) NOT NULL,
    description TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE (grade_id, subject_id, name),

    -- Target for quizzes' composite FK (keeps quiz.topic consistent with quiz.grade/subject).
    UNIQUE (id, grade_id, subject_id),

    -- A topic can only exist for a subject that is actually offered in that grade.
    FOREIGN KEY (grade_id, subject_id) REFERENCES grade_subjects (grade_id, subject_id)
);

CREATE TABLE concepts (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    topic_id    UUID NOT NULL REFERENCES topics(id) ON DELETE CASCADE,
    name        VARCHAR(200) NOT NULL,
    description TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE (topic_id, name)
);

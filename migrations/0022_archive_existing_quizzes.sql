-- Preserve the original placeholder catalogue and attempt history while
-- removing those quizzes from learner-facing discovery.
ALTER TABLE quizzes ADD COLUMN archived_at TIMESTAMPTZ;

UPDATE quizzes
SET archived_at = NOW(),
    is_published = FALSE
WHERE archived_at IS NULL;

CREATE INDEX idx_quizzes_active_browse
    ON quizzes (grade_id, subject_id, is_published)
    WHERE archived_at IS NULL;

-- KICD publishes separate Grade 1-3 designs for the three Religious
-- Education alternatives. Do not collapse these back into REL_ED.
INSERT INTO subjects (name, code, description) VALUES
    ('Christian Religious Education', 'CRE', 'Christian Religious Education activities.'),
    ('Hindu Religious Education', 'HRE', 'Hindu Religious Education activities.'),
    ('Islamic Religious Education', 'IRE', 'Islamic Religious Education activities.')
ON CONFLICT (code) DO UPDATE
SET name = EXCLUDED.name,
    description = EXCLUDED.description;

INSERT INTO grade_subjects (grade_id, subject_id)
SELECT g.id, s.id
FROM grades g
CROSS JOIN subjects s
WHERE g.code IN ('G1', 'G2', 'G3')
  AND s.code IN ('CRE', 'HRE', 'IRE')
ON CONFLICT DO NOTHING;

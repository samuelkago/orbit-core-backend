-- 0006: starter curriculum reference data (Grades 1-6 x 3 core subjects).
-- Admins can add more through the API. Idempotent by design.

INSERT INTO grades (name, code, level_number) VALUES
    ('Grade 1', 'G1', 1),
    ('Grade 2', 'G2', 2),
    ('Grade 3', 'G3', 3),
    ('Grade 4', 'G4', 4),
    ('Grade 5', 'G5', 5),
    ('Grade 6', 'G6', 6)
ON CONFLICT (code) DO NOTHING;

INSERT INTO subjects (name, code, description) VALUES
    ('Mathematics', 'MATH', 'Numbers, fractions, geometry and measurement'),
    ('English',     'ENG',  'Reading, grammar, vocabulary and writing'),
    ('Science',     'SCI',  'Living things, materials, energy and the environment')
ON CONFLICT (code) DO NOTHING;

INSERT INTO grade_subjects (grade_id, subject_id)
SELECT g.id, s.id FROM grades g CROSS JOIN subjects s
ON CONFLICT DO NOTHING;

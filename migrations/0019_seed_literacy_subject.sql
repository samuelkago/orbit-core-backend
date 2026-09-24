-- Literacy is an early-years learning area. Keep later language subjects such
-- as English and Kiswahili separate rather than replacing them.
INSERT INTO subjects (name, code, description)
VALUES (
    'Literacy',
    'LIT',
    'Foundational reading, writing, listening, speaking, vocabulary and comprehension skills.'
)
ON CONFLICT (code) DO UPDATE
SET name = EXCLUDED.name,
    description = EXCLUDED.description;

-- Make Literacy available to Lower Primary learners in Grades 1-3.
INSERT INTO grade_subjects (grade_id, subject_id)
SELECT g.id, s.id
FROM grades g
JOIN subjects s ON s.code = 'LIT'
WHERE g.code IN ('G1', 'G2', 'G3')
ON CONFLICT DO NOTHING;

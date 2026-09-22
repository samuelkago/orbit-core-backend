-- Complete Kenyan CBC school levels. Existing rows remain unchanged.
INSERT INTO grades (name, code, level_number) VALUES
    ('Pre-Primary 1', 'PP1', -1),
    ('Pre-Primary 2', 'PP2', 0),
    ('Grade 1', 'G1', 1),
    ('Grade 2', 'G2', 2),
    ('Grade 3', 'G3', 3),
    ('Grade 4', 'G4', 4),
    ('Grade 5', 'G5', 5),
    ('Grade 6', 'G6', 6),
    ('Grade 7', 'G7', 7),
    ('Grade 8', 'G8', 8),
    ('Grade 9', 'G9', 9),
    ('Grade 10', 'G10', 10),
    ('Grade 11', 'G11', 11),
    ('Grade 12', 'G12', 12)
ON CONFLICT (code) DO UPDATE
SET name = EXCLUDED.name, level_number = EXCLUDED.level_number;

-- Make the currently configured subjects available when adding resources to
-- every grade. Administrators can refine these relationships later.
INSERT INTO grade_subjects (grade_id, subject_id)
SELECT g.id, s.id FROM grades g CROSS JOIN subjects s
ON CONFLICT DO NOTHING;

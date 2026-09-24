-- Replace the original broad grade/subject cross-join with explicit CBC
-- mappings. Creative Arts and Social Studies are separate Grade 4-6 areas.
WITH allowed(grade_code, subject_code) AS (
    VALUES
        ('G1','ENG'), ('G1','KIS'), ('G1','MATH'), ('G1','LIT'), ('G1','ENV_ACT'), ('G1','CREATIVE_ACT'), ('G1','REL_ED'), ('G1','IND_LANG'),
        ('G2','ENG'), ('G2','KIS'), ('G2','MATH'), ('G2','LIT'), ('G2','ENV_ACT'), ('G2','CREATIVE_ACT'), ('G2','REL_ED'), ('G2','IND_LANG'),
        ('G3','ENG'), ('G3','KIS'), ('G3','MATH'), ('G3','LIT'), ('G3','ENV_ACT'), ('G3','CREATIVE_ACT'), ('G3','REL_ED'), ('G3','IND_LANG'),
        ('G4','ENG'), ('G4','KIS'), ('G4','MATH'), ('G4','SCI_TECH'), ('G4','SOC_ST'), ('G4','AGR_NUT'), ('G4','CREATIVE_ARTS'), ('G4','REL_ED'),
        ('G5','ENG'), ('G5','KIS'), ('G5','MATH'), ('G5','SCI_TECH'), ('G5','SOC_ST'), ('G5','AGR_NUT'), ('G5','CREATIVE_ARTS'), ('G5','REL_ED'),
        ('G6','ENG'), ('G6','KIS'), ('G6','MATH'), ('G6','SCI_TECH'), ('G6','SOC_ST'), ('G6','AGR_NUT'), ('G6','CREATIVE_ARTS'), ('G6','REL_ED'),
        ('G7','ENG'), ('G7','KIS'), ('G7','MATH'), ('G7','INT_SCI'), ('G7','SOC_ST'), ('G7','PRE_TECH'), ('G7','AGR_NUT'), ('G7','CREATIVE_SPORTS'), ('G7','REL_ED'),
        ('G8','ENG'), ('G8','KIS'), ('G8','MATH'), ('G8','INT_SCI'), ('G8','SOC_ST'), ('G8','PRE_TECH'), ('G8','AGR_NUT'), ('G8','CREATIVE_SPORTS'), ('G8','REL_ED'),
        ('G9','ENG'), ('G9','KIS'), ('G9','MATH'), ('G9','INT_SCI'), ('G9','SOC_ST'), ('G9','PRE_TECH'), ('G9','AGR_NUT'), ('G9','CREATIVE_SPORTS'), ('G9','REL_ED')
)
INSERT INTO grade_subjects (grade_id, subject_id)
SELECT g.id, s.id
FROM allowed a
JOIN grades g ON g.code = a.grade_code
JOIN subjects s ON s.code = a.subject_code
ON CONFLICT DO NOTHING;

-- Only remove an obsolete mapping when no curriculum or resource content uses
-- it. This makes the migration safe for installations with custom content.
WITH allowed(grade_code, subject_code) AS (
    VALUES
        ('G1','ENG'), ('G1','KIS'), ('G1','MATH'), ('G1','LIT'), ('G1','ENV_ACT'), ('G1','CREATIVE_ACT'), ('G1','REL_ED'), ('G1','IND_LANG'),
        ('G2','ENG'), ('G2','KIS'), ('G2','MATH'), ('G2','LIT'), ('G2','ENV_ACT'), ('G2','CREATIVE_ACT'), ('G2','REL_ED'), ('G2','IND_LANG'),
        ('G3','ENG'), ('G3','KIS'), ('G3','MATH'), ('G3','LIT'), ('G3','ENV_ACT'), ('G3','CREATIVE_ACT'), ('G3','REL_ED'), ('G3','IND_LANG'),
        ('G4','ENG'), ('G4','KIS'), ('G4','MATH'), ('G4','SCI_TECH'), ('G4','SOC_ST'), ('G4','AGR_NUT'), ('G4','CREATIVE_ARTS'), ('G4','REL_ED'),
        ('G5','ENG'), ('G5','KIS'), ('G5','MATH'), ('G5','SCI_TECH'), ('G5','SOC_ST'), ('G5','AGR_NUT'), ('G5','CREATIVE_ARTS'), ('G5','REL_ED'),
        ('G6','ENG'), ('G6','KIS'), ('G6','MATH'), ('G6','SCI_TECH'), ('G6','SOC_ST'), ('G6','AGR_NUT'), ('G6','CREATIVE_ARTS'), ('G6','REL_ED'),
        ('G7','ENG'), ('G7','KIS'), ('G7','MATH'), ('G7','INT_SCI'), ('G7','SOC_ST'), ('G7','PRE_TECH'), ('G7','AGR_NUT'), ('G7','CREATIVE_SPORTS'), ('G7','REL_ED'),
        ('G8','ENG'), ('G8','KIS'), ('G8','MATH'), ('G8','INT_SCI'), ('G8','SOC_ST'), ('G8','PRE_TECH'), ('G8','AGR_NUT'), ('G8','CREATIVE_SPORTS'), ('G8','REL_ED'),
        ('G9','ENG'), ('G9','KIS'), ('G9','MATH'), ('G9','INT_SCI'), ('G9','SOC_ST'), ('G9','PRE_TECH'), ('G9','AGR_NUT'), ('G9','CREATIVE_SPORTS'), ('G9','REL_ED')
)
DELETE FROM grade_subjects gs
USING grades g, subjects s
WHERE gs.grade_id = g.id
  AND gs.subject_id = s.id
  AND g.code IN ('G1','G2','G3','G4','G5','G6','G7','G8','G9')
  AND NOT EXISTS (SELECT 1 FROM allowed a WHERE a.grade_code = g.code AND a.subject_code = s.code)
  AND NOT EXISTS (SELECT 1 FROM topics t WHERE t.grade_id = gs.grade_id AND t.subject_id = gs.subject_id)
  AND NOT EXISTS (SELECT 1 FROM quizzes q WHERE q.grade_id = gs.grade_id AND q.subject_id = gs.subject_id)
  AND NOT EXISTS (SELECT 1 FROM learning_resources r WHERE r.grade_id = gs.grade_id AND r.subject_id = gs.subject_id);

-- Follow-up to 0023. Migration 0023 is immutable because it may already have
-- been applied. Ensure every canonical subject exists, then rebuild active
-- mappings without removing legacy rows needed by historical foreign keys.
INSERT INTO subjects (code, name, description) VALUES
    ('MATH', 'Mathematics', 'Numbers, measurement, geometry, patterns and mathematical reasoning.'),
    ('ENG', 'English', 'English listening, speaking, reading, language use and writing.'),
    ('KIS', 'Kiswahili', 'Kusikiliza, kuzungumza, kusoma, matumizi ya lugha na kuandika Kiswahili.'),
    ('CREATIVE_ACT', 'Creative Activities', 'Creative expression through art, music, movement and making.'),
    ('ENV_ACT', 'Environmental Activities', 'The social and natural environment, hygiene, nutrition and local resources.'),
    ('IND_LANG', 'Indigenous Languages', 'Communication and cultural expression in a named Kenyan indigenous language.'),
    ('CRE', 'Christian Religious Education', 'Christian beliefs, worship, values and responsible living.'),
    ('HRE', 'Hindu Religious Education', 'Hindu beliefs, worship, values and responsible living.'),
    ('IRE', 'Islamic Religious Education', 'Islamic beliefs, worship, values and responsible living.'),
    ('AGRIC', 'Agriculture', 'Agricultural production, sustainability, agribusiness and food systems.'),
    ('CREATIVE_ARTS', 'Creative Arts', 'Visual, musical and performance-based creative expression.'),
    ('SCI_TECH', 'Science and Technology', 'Scientific inquiry, living things, matter, energy and technology.'),
    ('SOC_ST', 'Social Studies', 'People, places, citizenship, culture and society.'),
    ('INT_SCI', 'Integrated Science', 'Connected ideas in biology, chemistry, physics and earth science.'),
    ('PRE_TECH', 'Pre-Technical Studies', 'Design, tools, materials, safety and introductory technical skills.'),
    ('BIO', 'Biology', 'Living organisms, life processes, ecosystems and biological investigation.'),
    ('BUS', 'Business Studies', 'Enterprise, finance, markets, management and ethical business.'),
    ('CHEM', 'Chemistry', 'Matter, substances, reactions and safe chemical investigation.'),
    ('FINE_ART', 'Fine Arts', 'Visual expression, technique, interpretation and artistic practice.'),
    ('GEN_SCI', 'General Science', 'Scientific literacy across living, physical and earth systems.'),
    ('GEOG', 'Geography', 'Places, environments, human activity and spatial relationships.'),
    ('HIST_CIT', 'History and Citizenship', 'Historical evidence, governance, identity and responsible citizenship.'),
    ('PHY', 'Physics', 'Forces, energy, motion, waves and physical measurement.')
ON CONFLICT (code) DO UPDATE
SET name = EXCLUDED.name,
    description = EXCLUDED.description;

UPDATE grade_subjects gs
SET is_active = FALSE
FROM grades g
WHERE gs.grade_id = g.id
  AND g.code IN ('PP1','PP2','G1','G2','G3','G4','G5','G6','G7','G8','G9','G10','G11','G12');

WITH canonical(grade_code, subject_codes) AS (
    VALUES
        ('PP1', ARRAY['LANG_ACT','MATH','CREATIVE_ACT','ENV_ACT','CRE','HRE','IRE']::text[]),
        ('PP2', ARRAY['LANG_ACT','MATH','CREATIVE_ACT','ENV_ACT','CRE','HRE','IRE']::text[]),
        ('G1', ARRAY['CREATIVE_ACT','CRE','ENG','ENV_ACT','HRE','IND_LANG','IRE','KIS','MATH']::text[]),
        ('G2', ARRAY['CREATIVE_ACT','CRE','ENG','ENV_ACT','HRE','IND_LANG','IRE','KIS','MATH']::text[]),
        ('G3', ARRAY['CREATIVE_ACT','CRE','ENG','ENV_ACT','HRE','IND_LANG','IRE','KIS','MATH']::text[]),
        ('G4', ARRAY['AGRIC','ARABIC','CREATIVE_ARTS','CRE','ENG','FRENCH','GERMAN','HRE','IND_LANG','IRE','KIS','MANDARIN','MATH','SCI_TECH','SOC_ST']::text[]),
        ('G5', ARRAY['AGRIC','ARABIC','CREATIVE_ARTS','CRE','ENG','FRENCH','GERMAN','HRE','IND_LANG','IRE','KIS','MANDARIN','MATH','SCI_TECH','SOC_ST']::text[]),
        ('G6', ARRAY['AGRIC','ARABIC','CREATIVE_ARTS','CRE','ENG','FRENCH','GERMAN','HRE','IND_LANG','IRE','KIS','MANDARIN','MATH','SCI_TECH','SOC_ST']::text[]),
        ('G7', ARRAY['AGRIC','ARABIC','CREATIVE_ARTS','CRE','ENG','FRENCH','GERMAN','HRE','IND_LANG','INT_SCI','IRE','KIS','MANDARIN','MATH','PRE_TECH','SOC_ST']::text[]),
        ('G8', ARRAY['AGRIC','ARABIC','CREATIVE_ARTS','CRE','ENG','FRENCH','GERMAN','HRE','IND_LANG','INT_SCI','IRE','KIS','MANDARIN','MATH','PRE_TECH','SOC_ST']::text[]),
        ('G9', ARRAY['AGRIC','ARABIC','CREATIVE_ARTS','CRE','ENG','FRENCH','GERMAN','HRE','IND_LANG','INT_SCI','IRE','KIS','MANDARIN','MATH','PRE_TECH','SOC_ST']::text[]),
        ('G10', ARRAY['AGRIC','ARABIC','AVIATION','BIO','BUILD_CONST','BUS','CHEM','CRE','CSL','COMP_ST','CORE_MATH','ELECTRICITY','ENG','ESS_MATH','KIS_LIT','FINE_ART','FRENCH','GEN_SCI','GEOG','GERMAN','HRE','HIST_CIT','HOME_SCI','ICT','IND_LANG','IRE','KIS','ENG_LIT','MANDARIN','MARINE_FISH','MEDIA_TECH','METALWORK','MUSIC_DANCE','PE','PHY','POWER_MECH','SPORTS_REC','THEATRE_FILM','WOODWORK']::text[]),
        ('G11', ARRAY['AGRIC','ARABIC','AVIATION','BIO','BUILD_CONST','BUS','CHEM','CRE','CSL','COMP_ST','CORE_MATH','ELECTRICITY','ENG','ESS_MATH','KIS_LIT','FINE_ART','FRENCH','GEN_SCI','GEOG','GERMAN','HRE','HIST_CIT','HOME_SCI','ICT','IND_LANG','IRE','KIS','ENG_LIT','MANDARIN','MARINE_FISH','MEDIA_TECH','METALWORK','MUSIC_DANCE','PE','PHY','POWER_MECH','SPORTS_REC','THEATRE_FILM','WOODWORK']::text[]),
        ('G12', ARRAY['AGRIC','ARABIC','AVIATION','BIO','BUILD_CONST','BUS','CHEM','CRE','CSL','COMP_ST','CORE_MATH','ELECTRICITY','ENG','ESS_MATH','KIS_LIT','FINE_ART','FRENCH','GEN_SCI','GEOG','GERMAN','HRE','HIST_CIT','HOME_SCI','ICT','IND_LANG','IRE','KIS','ENG_LIT','MANDARIN','MARINE_FISH','MEDIA_TECH','METALWORK','MUSIC_DANCE','PE','PHY','POWER_MECH','SPORTS_REC','THEATRE_FILM','WOODWORK']::text[])
)
INSERT INTO grade_subjects (grade_id, subject_id, is_active)
SELECT g.id, s.id, TRUE
FROM canonical c
JOIN grades g ON g.code = c.grade_code
JOIN subjects s ON s.code = ANY(c.subject_codes)
ON CONFLICT (grade_id, subject_id) DO UPDATE SET is_active = TRUE;

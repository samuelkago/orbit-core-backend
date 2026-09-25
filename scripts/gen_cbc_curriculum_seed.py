#!/usr/bin/env python3
"""Generate an unpublished KICD-aligned development catalogue seed.

Source scope: the official-design catalogue recorded in
docs/kicd-curriculum-memory.md. The generated questions are unpublished development
placeholders, not KICD-approved material; they require teacher/editor review and must
not replace the reviewed JSON content pipeline.
"""

import uuid

NS = uuid.UUID("b476cb98-7fe2-4f64-b6ed-e5bc5bc45ac8")


def uid(*parts: str) -> str:
    return str(uuid.uuid5(NS, "/".join(parts)))


def esc(value: str) -> str:
    return value.replace("'", "''")


# code: (name, description/focus, representative term, representative activity)
SUBJECTS = {
    "ENG": ("English", "reading, writing, speaking and listening in English", "comprehension", "read a passage and explain its main idea"),
    "KIS": ("Kiswahili", "kusoma, kuandika, kusikiliza na kuzungumza Kiswahili", "msamiati", "kusoma kifungu na kueleza wazo kuu"),
    "MATH": ("Mathematics", "numbers, patterns, measurement and mathematical reasoning", "calculation", "solve a number problem and explain the method"),
    "ENV_ACT": ("Environmental Activities", "the local environment, healthy living and responsible action", "environment", "observe and describe changes in the local surroundings"),
    "CREATIVE_ACT": ("Creative Activities", "creative expression through art, music, movement and making", "creativity", "create and explain an original piece of work"),
    "REL_ED": ("Religious Education", "beliefs, values, respectful living and religious traditions", "values", "discuss how a value can guide an everyday choice"),
    "IND_LANG": ("Indigenous Languages", "communication, stories and culture through an appropriate indigenous language", "oral tradition", "listen to and retell a local story accurately"),
    "SCI_TECH": ("Science & Technology", "scientific inquiry, living things, matter, energy and technology", "investigation", "carry out a fair observation and record the results"),
    "SOC_ST": ("Social Studies", "people, places, citizenship, culture and society", "citizenship", "use a map or community example to explain a social idea"),
    "AGR_NUT": ("Agriculture & Nutrition", "food production, nutrition, sustainable agriculture and healthy choices", "nutrition", "plan a balanced meal or a simple crop-care activity"),
    "CREATIVE_ARTS": ("Creative Arts", "visual, musical and performance-based creative expression", "composition", "design, perform or present an original creative work"),
    "INT_SCI": ("Integrated Science", "connected ideas in biology, chemistry, physics and earth science", "evidence", "investigate a scientific question and interpret observations"),
    "PRE_TECH": ("Pre-Technical Studies", "design, tools, materials, safety and introductory technical skills", "design", "make a labelled plan for a safe practical project"),
    "CREATIVE_SPORTS": ("Creative Arts & Sports", "creative performance, physical literacy, teamwork and wellbeing", "performance", "practise and evaluate a creative or sporting routine"),
    "BIO": ("Biology", "living organisms, life processes, ecosystems and biological investigation", "cell", "observe biological evidence and draw a supported conclusion"),
    "CHEM": ("Chemistry", "matter, substances, reactions and safe chemical investigation", "reaction", "compare substances through a controlled practical investigation"),
    "PHY": ("Physics", "forces, energy, motion, waves and physical measurement", "force", "measure a physical quantity and interpret the pattern"),
    "COMP_SCI": ("Computer Science", "algorithms, programming, data and computing systems", "algorithm", "write and test a step-by-step solution to a problem"),
    "AGRIC": ("Agriculture", "agricultural production, sustainability, agribusiness and food systems", "production", "evaluate a farming practice using evidence"),
    "GEN_SCI": ("General Science", "scientific literacy across living, physical and earth systems", "inquiry", "use evidence to explain a scientific observation"),
    "APP_SCI": ("Applied Sciences", "using scientific knowledge to solve practical human problems", "application", "design a science-based response to a practical need"),
    "TECH_ST": ("Technical Studies", "technical design, materials, systems, production and safety", "prototype", "develop and evaluate a safe technical solution"),
    "ENG_ST": ("Engineering Studies", "engineering design, systems, structures and problem solving", "engineering design", "test a prototype against stated requirements"),
    "GEOG": ("Geography", "places, environments, human activity and spatial relationships", "location", "interpret a map and explain a geographic pattern"),
    "HIST_CIT": ("History & Citizenship", "historical evidence, governance, identity and responsible citizenship", "historical evidence", "compare sources before making a historical claim"),
    "BUS": ("Business Studies", "enterprise, finance, markets, management and ethical business", "enterprise", "prepare a simple business decision using costs and benefits"),
    "ECON": ("Economics", "choices, resources, markets, production and economic wellbeing", "scarcity", "analyse how limited resources affect a choice"),
    "LANG": ("Languages", "multilingual communication, interpretation and cultural understanding", "communication", "compare meaning and expression across languages"),
    "HUM": ("Humanities", "human experience, society, ideas, evidence and culture", "society", "interpret evidence about a human or social question"),
    "MUSIC": ("Music", "listening, performance, composition and musical understanding", "rhythm", "perform or compose a short musical phrase"),
    "FINE_ART": ("Fine Art", "visual expression, technique, interpretation and artistic practice", "composition", "create and critique a visual artwork"),
    "THEATRE": ("Theatre", "acting, script, stagecraft, interpretation and dramatic production", "character", "rehearse a scene and justify performance choices"),
    "SPORTS": ("Sports", "physical performance, tactics, fitness, teamwork and fair play", "fitness", "perform a skill safely and evaluate technique"),
    "DANCE": ("Dance", "movement, choreography, performance and cultural expression", "choreography", "create and perform a purposeful movement sequence"),
    "PERF_ARTS": ("Performing Arts", "live artistic performance combining interpretation and presentation", "performance", "rehearse and present a performance for an audience"),
    "VIS_ARTS": ("Visual Arts", "visual communication, media, design and critical interpretation", "visual design", "develop and explain a visual response to a theme"),
    "LANG_ACT": ("Language Activities", "pre-primary listening, speaking, pre-reading and pre-writing", "communication", "listen and respond during a familiar language activity"),
    "ARABIC": ("Arabic", "Arabic language and communication", "communication", "use Arabic in an age-appropriate communication task"),
    "FRENCH": ("French", "French language and communication", "communication", "use French in an age-appropriate communication task"),
    "GERMAN": ("German", "German language and communication", "communication", "use German in an age-appropriate communication task"),
    "MANDARIN": ("Mandarin Chinese", "Mandarin Chinese language and communication", "communication", "use Mandarin Chinese in an age-appropriate communication task"),
    "CRE": ("Christian Religious Education", "Christian beliefs, worship, values and responsible living", "Christian values", "apply a Christian value in a familiar situation"),
    "HRE": ("Hindu Religious Education", "Hindu beliefs, worship, values and responsible living", "Hindu values", "apply a Hindu value in a familiar situation"),
    "IRE": ("Islamic Religious Education", "Islamic beliefs, worship, values and responsible living", "Islamic values", "apply an Islamic value in a familiar situation"),
    "AVIATION": ("Aviation", "aviation systems, operations and safety", "aviation safety", "explain a safe aviation practice"),
    "BUILD_CONST": ("Building Construction", "building materials, processes and safety", "construction", "evaluate a safe building process"),
    "CSL": ("Community Service Learning", "community-based experiential learning and responsible citizenship", "community service", "plan a responsible community action"),
    "COMP_ST": ("Computer Studies", "computing systems, programming, data and digital skills", "computing", "apply a computing concept to solve a problem"),
    "CORE_MATH": ("Core Mathematics", "Senior School core mathematical concepts and reasoning", "reasoning", "solve and explain a mathematical problem"),
    "ELECTRICITY": ("Electricity", "electrical principles, installation and safety", "electrical safety", "apply an electrical principle safely"),
    "ESS_MATH": ("Essential Mathematics", "practical Senior School mathematics and quantitative reasoning", "quantitative reasoning", "solve a practical mathematical problem"),
    "KIS_LIT": ("Fasihi ya Kiswahili", "uchanganuzi na uhakiki wa fasihi ya Kiswahili", "fasihi", "kuchanganua kazi ya fasihi ya Kiswahili"),
    "HOME_SCI": ("Home Science", "food, nutrition, textiles, home management and wellbeing", "home management", "apply a home science skill safely"),
    "ICT": ("Information and Communication Technology", "digital systems, communication technology and applied ICT", "digital systems", "use an ICT system responsibly"),
    "ENG_LIT": ("Literature in English", "study and interpretation of literature in English", "literary interpretation", "interpret evidence from a literary text"),
    "MARINE_FISH": ("Marine and Fisheries Technology", "marine environments, fisheries production and related technology", "fisheries", "evaluate a sustainable fisheries practice"),
    "MEDIA_TECH": ("Media Technology", "media production, communication and technology", "media production", "plan an effective media product"),
    "METALWORK": ("Metalwork", "metal materials, tools, processes and safety", "metalwork", "select a safe metalworking process"),
    "MUSIC_DANCE": ("Music and Dance", "music and dance performance, composition and appreciation", "performance", "create or evaluate a music and dance performance"),
    "PE": ("Physical Education", "movement, fitness, health and physical performance", "fitness", "perform a physical activity safely"),
    "POWER_MECH": ("Power Mechanics", "engines, mechanical power systems and workshop safety", "mechanical systems", "apply a power mechanics principle safely"),
    "SPORTS_REC": ("Sports and Recreation", "sports performance, coaching, recreation and wellbeing", "sports performance", "evaluate a safe sporting technique"),
    "THEATRE_FILM": ("Theatre and Film", "theatre, film, performance and production", "production", "plan or evaluate a theatre and film production choice"),
    "WOODWORK": ("Woodwork", "wood materials, tools, construction processes and safety", "woodwork", "select a safe woodworking process"),
}

PRE_PRIMARY = ["LANG_ACT", "MATH", "CREATIVE_ACT", "ENV_ACT", "CRE", "HRE", "IRE"]
LOWER = ["CREATIVE_ACT", "CRE", "ENG", "ENV_ACT", "HRE", "IND_LANG", "IRE", "KIS", "MATH"]
UPPER = ["AGRIC", "ARABIC", "CREATIVE_ARTS", "CRE", "ENG", "FRENCH", "GERMAN", "HRE", "IND_LANG", "IRE", "KIS", "MANDARIN", "MATH", "SCI_TECH", "SOC_ST"]
JUNIOR = ["AGRIC", "ARABIC", "CREATIVE_ARTS", "CRE", "ENG", "FRENCH", "GERMAN", "HRE", "IND_LANG", "INT_SCI", "IRE", "KIS", "MANDARIN", "MATH", "PRE_TECH", "SOC_ST"]
SENIOR = [
    "AGRIC", "ARABIC", "AVIATION", "BIO", "BUILD_CONST", "BUS", "CHEM", "CRE", "CSL", "COMP_ST",
    "CORE_MATH", "ELECTRICITY", "ENG", "ESS_MATH", "KIS_LIT", "FINE_ART", "FRENCH", "GEN_SCI", "GEOG",
    "GERMAN", "HRE", "HIST_CIT", "HOME_SCI", "ICT", "IND_LANG", "IRE", "KIS", "ENG_LIT", "MANDARIN",
    "MARINE_FISH", "MEDIA_TECH", "METALWORK", "MUSIC_DANCE", "PE", "PHY", "POWER_MECH", "SPORTS_REC",
    "THEATRE_FILM", "WOODWORK",
]

GRADE_SUBJECTS = {
    -1: PRE_PRIMARY,
    0: PRE_PRIMARY,
    **{grade: LOWER for grade in range(1, 4)},
    **{grade: UPPER for grade in range(4, 7)},
    **{grade: JUNIOR for grade in range(7, 10)},
    **{grade: SENIOR for grade in range(10, 13)},
}


def sql_values(rows: list[str]) -> str:
    return ",\n".join(f"  {row}" for row in rows)


def distractors(subject_index: int, field_index: int, correct: str, shift: int) -> list[str]:
    """Pick three distinct alternatives that cannot duplicate the correct answer."""
    values = []
    for offset in range(len(SUBJECTS)):
        candidate = all_subject_values[(subject_index + shift + offset) % len(all_subject_values)][field_index]
        if candidate != correct and candidate not in values:
            values.append(candidate)
        if len(values) == 3:
            return values
    raise ValueError(f"not enough unique distractors for {correct!r}")


out = [
    "-- GENERATED by scripts/gen_cbc_curriculum_seed.py; safe to run repeatedly.",
    "-- KICD-aligned development catalogue; all generated questions/quizzes are unpublished.",
    "-- Questions are diagnostic placeholders and require teacher/editor review.",
    "BEGIN;",
    "",
]

out.append("INSERT INTO grades (name, code, level_number) VALUES")
out.append(sql_values(["('Pre-Primary 1', 'PP1', -1)", "('Pre-Primary 2', 'PP2', 0)"] + [f"('Grade {grade}', 'G{grade}', {grade})" for grade in range(1, 13)]))
out.append("ON CONFLICT (code) DO UPDATE SET name = EXCLUDED.name, level_number = EXCLUDED.level_number;\n")

# SCI is the pre-existing reference-data code. Reuse its row as Science & Technology.
out.append("UPDATE subjects SET code = 'SCI_TECH', name = 'Science & Technology', description = "
           "'Scientific inquiry, living things, matter, energy and technology' WHERE code = 'SCI';\n")

subject_rows = []
for code, (name, focus, _, _) in SUBJECTS.items():
    subject_rows.append(f"('{code}', '{esc(name)}', '{esc(focus.capitalize())}')")
out.append("INSERT INTO subjects (code, name, description) VALUES")
out.append(sql_values(subject_rows))
out.append("ON CONFLICT (code) DO UPDATE SET name = EXCLUDED.name, description = EXCLUDED.description;\n")

links = []
for grade, codes in GRADE_SUBJECTS.items():
    grade_code = "PP1" if grade == -1 else "PP2" if grade == 0 else f"G{grade}"
    for code in codes:
        links.append(
            f"((SELECT id FROM grades WHERE code = '{grade_code}'), "
            f"(SELECT id FROM subjects WHERE code = '{code}'))"
        )
out.append("INSERT INTO grade_subjects (grade_id, subject_id) VALUES")
out.append(sql_values(links))
out.append("ON CONFLICT (grade_id, subject_id) DO UPDATE SET is_active = TRUE;\n")

# Remove the obsolete lower-primary Science links created by the old reference seed,
# but only when no authored topic/quiz depends on them.
out.append("""DELETE FROM grade_subjects gs
USING grades g, subjects s
WHERE gs.grade_id = g.id AND gs.subject_id = s.id
  AND g.code IN ('G1', 'G2', 'G3') AND s.code = 'SCI_TECH'
  AND NOT EXISTS (SELECT 1 FROM topics t WHERE t.grade_id = g.id AND t.subject_id = s.id)
  AND NOT EXISTS (SELECT 1 FROM quizzes q WHERE q.grade_id = g.id AND q.subject_id = s.id);\n""")

all_subject_values = list(SUBJECTS.values())
for grade, codes in GRADE_SUBJECTS.items():
    grade_code = "PP1" if grade == -1 else "PP2" if grade == 0 else f"G{grade}"
    grade_name = "Pre-Primary 1" if grade == -1 else "Pre-Primary 2" if grade == 0 else f"Grade {grade}"
    for subject_index, code in enumerate(codes):
        name, focus, term, activity = SUBJECTS[code]
        topic_id = uid("topic", str(grade), code)
        concept_id = uid("concept", str(grade), code)
        quiz_id = uid("quiz", str(grade), code)

        out.append(
            "INSERT INTO topics (id, grade_id, subject_id, name, description) VALUES\n"
            f"  ('{topic_id}', (SELECT id FROM grades WHERE code = '{grade_code}'), "
            f"(SELECT id FROM subjects WHERE code = '{code}'), 'Foundations of {esc(name)}', "
            f"'Starter {grade_name} topic covering {esc(focus)}')\n"
            "ON CONFLICT (grade_id, subject_id, name) DO UPDATE SET description = EXCLUDED.description;"
        )
        out.append(
            "INSERT INTO concepts (id, topic_id, name, description) VALUES\n"
            f"  ('{concept_id}', '{topic_id}', 'Core {esc(name)} skills', "
            f"'Introductory concepts for the {grade_name} {esc(name)} diagnostic quiz')\n"
            "ON CONFLICT (topic_id, name) DO UPDATE SET description = EXCLUDED.description;"
        )

        wrong_focus = distractors(subject_index, 1, focus, 1)
        wrong_activity = distractors(subject_index, 3, activity, 5)
        wrong_terms = distractors(subject_index, 2, term, 9)
        questions = [
            (f"What is a main focus of {name}?", focus, wrong_focus, f"{name} develops understanding of {focus}."),
            (f"Which activity best fits a {grade_name} {name} lesson?", activity, wrong_activity, f"This activity directly practises {focus}."),
            (f"Which term is most closely connected to {name}?", term, wrong_terms, f"{term.capitalize()} is a representative idea used in {name}."),
        ]

        question_ids = []
        for question_index, (text, correct, wrong, explanation) in enumerate(questions, 1):
            question_id = uid("question", str(grade), code, str(question_index))
            question_ids.append(question_id)
            out.append(
                "INSERT INTO questions (id, concept_id, question_text, difficulty, explanation, points, estimated_time_seconds, is_published) VALUES\n"
                f"  ('{question_id}', '{concept_id}', '{esc(text)}', 'easy', '{esc(explanation)}', 10, 45, FALSE)\n"
                "ON CONFLICT (id) DO UPDATE SET question_text = EXCLUDED.question_text, explanation = EXCLUDED.explanation, is_published = FALSE;"
            )
            choices = list(wrong)
            choices.insert((question_index - 1) % 4, correct)
            option_rows = []
            for option_index, choice in enumerate(choices, 1):
                option_rows.append(
                    f"('{uid('option', question_id, str(option_index))}', '{question_id}', "
                    f"'{esc(choice)}', {option_index}, {'TRUE' if choice == correct else 'FALSE'})"
                )
            out.append("INSERT INTO question_options (id, question_id, option_text, option_order, is_correct) VALUES")
            out.append(sql_values(option_rows))
            out.append("ON CONFLICT (id) DO UPDATE SET option_text = EXCLUDED.option_text, is_correct = EXCLUDED.is_correct;\n")

        out.append(
            "INSERT INTO quizzes (id, title, description, grade_id, subject_id, topic_id, difficulty, is_free, "
            "time_limit_seconds, pass_percentage, is_published) VALUES\n"
            f"  ('{quiz_id}', '{grade_name} {esc(name)} Foundations', "
            f"'A starter diagnostic quiz for {grade_name} {esc(name)}; teacher review required', "
            f"(SELECT id FROM grades WHERE code = '{grade_code}'), (SELECT id FROM subjects WHERE code = '{code}'), "
            f"'{topic_id}', 'easy', TRUE, 300, 60, FALSE)\n"
            "ON CONFLICT (id) DO UPDATE SET title = EXCLUDED.title, description = EXCLUDED.description, is_published = FALSE;"
        )
        quiz_rows = [f"('{quiz_id}', '{question_id}', {index}, 10)" for index, question_id in enumerate(question_ids, 1)]
        out.append("INSERT INTO quiz_questions (quiz_id, question_id, question_order, points) VALUES")
        out.append(sql_values(quiz_rows))
        out.append("ON CONFLICT DO NOTHING;\n")

out.append("COMMIT;")
print("\n".join(out))

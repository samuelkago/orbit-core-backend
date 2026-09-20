#!/usr/bin/env python3
"""Generate the broad Kenyan CBC/CBE starter catalogue seed.

Source scope: the curriculum outline supplied for this project. It groups learning
areas by grade bands, so each listed subject is assigned to every grade in its band.
The generated questions are starter diagnostic content, not KICD-approved material;
they require teacher/editor review before real classroom use.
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
}

LOWER = ["ENG", "KIS", "MATH", "ENV_ACT", "CREATIVE_ACT", "REL_ED", "IND_LANG"]
UPPER = ["ENG", "KIS", "MATH", "SCI_TECH", "SOC_ST", "AGR_NUT", "CREATIVE_ARTS", "REL_ED"]
JUNIOR = ["MATH", "ENG", "KIS", "INT_SCI", "SOC_ST", "PRE_TECH", "AGR_NUT", "CREATIVE_SPORTS", "REL_ED"]
SENIOR = [
    "MATH", "BIO", "CHEM", "PHY", "COMP_SCI", "AGRIC", "GEN_SCI", "APP_SCI", "TECH_ST", "ENG_ST",
    "GEOG", "HIST_CIT", "BUS", "ECON", "REL_ED", "LANG", "HUM", "MUSIC", "FINE_ART", "THEATRE",
    "SPORTS", "DANCE", "PERF_ARTS", "VIS_ARTS",
]

GRADE_SUBJECTS = {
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
    "-- Broad CBC/CBE starter catalogue derived from the supplied grade-band outline.",
    "-- Questions are diagnostic starter content and require teacher/editor review.",
    "BEGIN;",
    "",
]

out.append("INSERT INTO grades (name, code, level_number) VALUES")
out.append(sql_values([f"('Grade {grade}', 'G{grade}', {grade})" for grade in range(1, 13)]))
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
    for code in codes:
        links.append(
            f"((SELECT id FROM grades WHERE code = 'G{grade}'), "
            f"(SELECT id FROM subjects WHERE code = '{code}'))"
        )
out.append("INSERT INTO grade_subjects (grade_id, subject_id) VALUES")
out.append(sql_values(links))
out.append("ON CONFLICT DO NOTHING;\n")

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
    for subject_index, code in enumerate(codes):
        name, focus, term, activity = SUBJECTS[code]
        topic_id = uid("topic", str(grade), code)
        concept_id = uid("concept", str(grade), code)
        quiz_id = uid("quiz", str(grade), code)

        out.append(
            "INSERT INTO topics (id, grade_id, subject_id, name, description) VALUES\n"
            f"  ('{topic_id}', (SELECT id FROM grades WHERE code = 'G{grade}'), "
            f"(SELECT id FROM subjects WHERE code = '{code}'), 'Foundations of {esc(name)}', "
            f"'Starter Grade {grade} topic covering {esc(focus)}')\n"
            "ON CONFLICT (grade_id, subject_id, name) DO UPDATE SET description = EXCLUDED.description;"
        )
        out.append(
            "INSERT INTO concepts (id, topic_id, name, description) VALUES\n"
            f"  ('{concept_id}', '{topic_id}', 'Core {esc(name)} skills', "
            f"'Introductory concepts for the Grade {grade} {esc(name)} diagnostic quiz')\n"
            "ON CONFLICT (topic_id, name) DO UPDATE SET description = EXCLUDED.description;"
        )

        wrong_focus = distractors(subject_index, 1, focus, 1)
        wrong_activity = distractors(subject_index, 3, activity, 5)
        wrong_terms = distractors(subject_index, 2, term, 9)
        questions = [
            (f"What is a main focus of {name}?", focus, wrong_focus, f"{name} develops understanding of {focus}."),
            (f"Which activity best fits a Grade {grade} {name} lesson?", activity, wrong_activity, f"This activity directly practises {focus}."),
            (f"Which term is most closely connected to {name}?", term, wrong_terms, f"{term.capitalize()} is a representative idea used in {name}."),
        ]

        question_ids = []
        for question_index, (text, correct, wrong, explanation) in enumerate(questions, 1):
            question_id = uid("question", str(grade), code, str(question_index))
            question_ids.append(question_id)
            out.append(
                "INSERT INTO questions (id, concept_id, question_text, difficulty, explanation, points, estimated_time_seconds, is_published) VALUES\n"
                f"  ('{question_id}', '{concept_id}', '{esc(text)}', 'easy', '{esc(explanation)}', 10, 45, TRUE)\n"
                "ON CONFLICT (id) DO UPDATE SET question_text = EXCLUDED.question_text, explanation = EXCLUDED.explanation, is_published = TRUE;"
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
            f"  ('{quiz_id}', 'Grade {grade} {esc(name)} Foundations', "
            f"'A starter diagnostic quiz for Grade {grade} {esc(name)}; teacher review required', "
            f"(SELECT id FROM grades WHERE code = 'G{grade}'), (SELECT id FROM subjects WHERE code = '{code}'), "
            f"'{topic_id}', 'easy', TRUE, 300, 60, TRUE)\n"
            "ON CONFLICT (id) DO UPDATE SET title = EXCLUDED.title, description = EXCLUDED.description, is_published = TRUE;"
        )
        quiz_rows = [f"('{quiz_id}', '{question_id}', {index}, 10)" for index, question_id in enumerate(question_ids, 1)]
        out.append("INSERT INTO quiz_questions (quiz_id, question_id, question_order, points) VALUES")
        out.append(sql_values(quiz_rows))
        out.append("ON CONFLICT DO NOTHING;\n")

out.append("COMMIT;")
print("\n".join(out))

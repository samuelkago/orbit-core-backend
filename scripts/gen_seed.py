#!/usr/bin/env python3
"""Generates seeds/demo_grade4_math.sql (idempotent, deterministic UUIDs).

    python3 scripts/gen_seed.py > seeds/demo_grade4_math.sql

Content: Grade 4 Mathematics -> 3 topics, 10 concepts, 50 questions, 5 quizzes.
Every question has 4 options; the correct position rotates so the key isn't guessable.
"""
import uuid

NS = uuid.UUID("6f1f0c1e-5a53-4c1e-9d0e-1a2b3c4d5e6f")
def uid(*parts): return str(uuid.uuid5(NS, "/".join(parts)))
def esc(s): return s.replace("'", "''")

# topic -> concept -> [(question, correct, [3 wrong], explanation, difficulty)]
CONTENT = {
 "Numbers": {"desc": "Place value, rounding and comparing whole numbers", "concepts": {
  "Place value": [
   ("In 4,637, what is the value of the digit 6?", "600", ["6", "60", "6,000"], "The 6 is in the hundreds place, so its value is 6 x 100 = 600.", "easy"),
   ("In 52,918, what is the value of the digit 5?", "50,000", ["5,000", "500", "5"], "The 5 is in the ten-thousands place: 5 x 10,000 = 50,000.", "medium"),
   ("In 3,084, what is the value of the digit 8?", "80", ["8", "800", "8,000"], "The 8 is in the tens place: 8 x 10 = 80.", "easy"),
   ("In 71,205, what is the value of the digit 1?", "1,000", ["100", "10", "10,000"], "Reading from the right: 5 ones, 0 tens, 2 hundreds, 1 thousand, 7 ten-thousands.", "medium"),
   ("In 9,462, what is the value of the digit 4?", "400", ["4", "40", "4,000"], "The 4 is in the hundreds place: 4 x 100 = 400.", "easy")],
  "Rounding": [
   ("Round 47 to the nearest ten.", "50", ["40", "45", "60"], "The ones digit is 7 (5 or more), so round up to 50.", "easy"),
   ("Round 356 to the nearest hundred.", "400", ["300", "350", "360"], "The tens digit is 5, so round the hundreds up: 400.", "easy"),
   ("Round 2,450 to the nearest hundred.", "2,500", ["2,400", "2,000", "3,000"], "The tens digit is 5, so round up to 2,500.", "medium"),
   ("Round 8,499 to the nearest thousand.", "8,000", ["9,000", "8,500", "8,400"], "The hundreds digit is 4 (less than 5), so round down to 8,000.", "medium"),
   ("Round 1,275 to the nearest ten.", "1,280", ["1,270", "1,300", "1,200"], "The ones digit is 5, so round the tens up: 1,280.", "medium")],
  "Comparing numbers": [
   ("Which is the greatest number?", "4,605", ["4,506", "4,560", "4,065"], "All start with 4. Compare hundreds: 6 is the largest, and 4,605 beats 4,065.", "easy"),
   ("Which is the smallest number?", "7,189", ["7,891", "7,819", "7,918"], "Compare hundreds: 1 is the smallest hundreds digit.", "easy"),
   ("Which symbol makes this true?  3,482 __ 3,428", ">", ["<", "=", "+"], "Thousands and hundreds match; tens: 8 > 2, so 3,482 is greater.", "easy"),
   ("Which symbol makes this true?  9,099 __ 9,100", "<", [">", "=", "-"], "Hundreds: 0 < 1, so 9,099 is less than 9,100.", "medium"),
   ("Which list is in order from least to greatest?", "1,205; 1,250; 1,502; 1,520", ["1,250; 1,205; 1,502; 1,520", "1,520; 1,502; 1,250; 1,205", "1,205; 1,502; 1,250; 1,520"], "Compare place by place from the left; each next number must be larger.", "medium")],
 }},
 "Fractions": {"desc": "Equivalent fractions, adding, subtracting and comparing", "concepts": {
  "Equivalent fractions": [
   ("1/2 = ?/8", "4", ["2", "3", "8"], "Multiply top and bottom by 4: 1/2 = 4/8.", "easy"),
   ("3/4 = 6/?", "8", ["6", "4", "12"], "The numerator doubled (3 to 6), so the denominator doubles too: 4 to 8.", "easy"),
   ("Which fraction is equivalent to 2/3?", "4/6", ["3/4", "2/6", "5/6"], "Multiply top and bottom by 2: 2/3 = 4/6.", "easy"),
   ("2/5 = ?/15", "6", ["3", "5", "10"], "The denominator was multiplied by 3, so multiply the numerator by 3: 2 x 3 = 6.", "medium"),
   ("Which fraction is equivalent to 6/8?", "3/4", ["2/3", "4/6", "6/4"], "Divide top and bottom by 2: 6/8 = 3/4.", "medium")],
  "Adding fractions": [
   ("1/5 + 2/5 = ?", "3/5", ["3/10", "2/5", "1/5"], "Same denominator: add the numerators, keep the denominator.", "easy"),
   ("3/8 + 2/8 = ?", "5/8", ["5/16", "6/8", "1/8"], "3 + 2 = 5 eighths.", "easy"),
   ("2/6 + 3/6 = ?", "5/6", ["5/12", "6/6", "1/6"], "2 + 3 = 5 sixths.", "easy"),
   ("4/10 + 5/10 = ?", "9/10", ["9/20", "1/10", "10/10"], "4 + 5 = 9 tenths.", "easy"),
   ("What is 1/2 + 1/4?", "3/4", ["1/4", "2/4", "4/6"], "1/2 is equivalent to 2/4, and 2/4 + 1/4 = 3/4.", "medium")],
  "Subtracting fractions": [
   ("5/6 - 2/6 = ?", "3/6", ["7/6", "3/12", "2/6"], "Same denominator: subtract the numerators, 5 - 2 = 3.", "easy"),
   ("7/8 - 3/8 = ?", "4/8", ["10/8", "4/16", "3/8"], "7 - 3 = 4 eighths.", "easy"),
   ("9/10 - 4/10 = ?", "5/10", ["13/10", "5/20", "4/10"], "9 - 4 = 5 tenths.", "easy"),
   ("3/4 - 1/4 = ?", "2/4", ["4/4", "2/8", "3/4"], "3 - 1 = 2 quarters.", "easy"),
   ("1 - 1/3 = ?", "2/3", ["1/3", "0/3", "3/3"], "1 is the same as 3/3, and 3/3 - 1/3 = 2/3.", "medium")],
  "Comparing fractions": [
   ("Which fraction is greater: 3/8 or 5/8?", "5/8", ["3/8", "They are equal", "Cannot tell"], "Same denominator: the larger numerator is the larger fraction.", "easy"),
   ("Which fraction is greater: 1/2 or 1/4?", "1/2", ["1/4", "They are equal", "Cannot tell"], "Halves are bigger pieces than quarters.", "easy"),
   ("Which symbol makes this true?  3/4 __ 2/4", ">", ["<", "=", "+"], "Same denominator, and 3 > 2.", "easy"),
   ("Which fraction is closest to 1 whole?", "7/8", ["1/8", "1/2", "3/8"], "7/8 is only 1/8 short of a whole.", "medium"),
   ("Which shows 1/6, 5/6 and 3/6 from least to greatest?", "1/6, 3/6, 5/6", ["5/6, 3/6, 1/6", "3/6, 1/6, 5/6", "1/6, 5/6, 3/6"], "Same denominator: order by numerator 1, 3, 5.", "medium")],
 }},
 "Geometry": {"desc": "Angles, perimeter and 2D shapes", "concepts": {
  "Angles": [
   ("How many degrees is a right angle?", "90", ["45", "180", "360"], "A right angle is a quarter turn: 90 degrees.", "easy"),
   ("An angle smaller than 90 degrees is called…", "acute", ["obtuse", "right", "straight"], "Acute angles are less than 90 degrees.", "easy"),
   ("An angle between 90 and 180 degrees is called…", "obtuse", ["acute", "right", "reflex"], "Obtuse angles are more than 90 but less than 180 degrees.", "medium"),
   ("How many degrees is a straight angle?", "180", ["90", "270", "360"], "A straight line is a half turn: 180 degrees.", "easy"),
   ("How many degrees are there in a full turn?", "360", ["90", "180", "270"], "A full rotation is 360 degrees.", "easy")],
  "Perimeter": [
   ("A rectangle is 5 cm long and 3 cm wide. What is its perimeter?", "16 cm", ["15 cm", "8 cm", "30 cm"], "5 + 3 + 5 + 3 = 16 cm.", "easy"),
   ("A square has sides of 6 cm. What is its perimeter?", "24 cm", ["12 cm", "36 cm", "18 cm"], "4 x 6 = 24 cm.", "easy"),
   ("A triangle has sides of 4 cm, 5 cm and 6 cm. What is its perimeter?", "15 cm", ["120 cm", "10 cm", "14 cm"], "4 + 5 + 6 = 15 cm.", "easy"),
   ("A rectangle is 10 m long and 7 m wide. What is its perimeter?", "34 m", ["17 m", "70 m", "27 m"], "10 + 7 + 10 + 7 = 34 m.", "medium"),
   ("A square has a perimeter of 20 cm. How long is each side?", "5 cm", ["4 cm", "10 cm", "80 cm"], "20 / 4 = 5 cm.", "medium")],
  "Shapes": [
   ("How many sides does a hexagon have?", "6", ["5", "8", "4"], "Hex means six.", "easy"),
   ("Which shape has 4 equal sides and 4 right angles?", "Square", ["Rectangle", "Triangle", "Trapezoid"], "A rectangle's sides need not all be equal; a square's are.", "easy"),
   ("How many vertices (corners) does a triangle have?", "3", ["2", "4", "6"], "Tri means three.", "easy"),
   ("How many sides does a pentagon have?", "5", ["6", "4", "8"], "Penta means five.", "easy"),
   ("Which quadrilateral has exactly one pair of parallel sides?", "Trapezoid", ["Rectangle", "Square", "Rhombus"], "Rectangles, squares and rhombuses have two pairs of parallel sides.", "medium")],
 }},
}

QUIZZES = [  # (title, description, difficulty, topic or None, [(topic, concept)])
 ("Numbers Practice 01", "Place value and rounding", "easy", "Numbers", [("Numbers", "Place value"), ("Numbers", "Rounding")]),
 ("Fractions Practice 01", "Equivalent fractions and adding fractions", "easy", "Fractions", [("Fractions", "Equivalent fractions"), ("Fractions", "Adding fractions")]),
 ("Fractions Practice 02", "Subtracting and comparing fractions", "medium", "Fractions", [("Fractions", "Subtracting fractions"), ("Fractions", "Comparing fractions")]),
 ("Geometry Practice 01", "Angles and perimeter", "medium", "Geometry", [("Geometry", "Angles"), ("Geometry", "Perimeter")]),
 ("Grade 4 Mixed Challenge", "Comparing numbers and shapes", "medium", None, [("Numbers", "Comparing numbers"), ("Geometry", "Shapes")]),
]

G = "(SELECT id FROM grades WHERE code = 'G4')"
S = "(SELECT id FROM subjects WHERE code = 'MATH')"
out = ["-- GENERATED by scripts/gen_seed.py; safe to run repeatedly.",
       "-- Grade 4 Mathematics demo content: 3 topics, 10 concepts, 50 questions, 5 quizzes.",
       "-- Requires migration 0006 (grades + subjects). Questions and quizzes are published.",
       "BEGIN;", ""]

out.append("INSERT INTO topics (id, grade_id, subject_id, name, description) VALUES")
out.append(",\n".join(f"  ('{uid('topic', t)}', {G}, {S}, '{esc(t)}', '{esc(v['desc'])}')" for t, v in CONTENT.items()))
out.append("ON CONFLICT DO NOTHING;\n")

rows = [f"  ('{uid('concept', t, c)}', '{uid('topic', t)}', '{esc(c)}')" for t, v in CONTENT.items() for c in v["concepts"]]
out.append("INSERT INTO concepts (id, topic_id, name) VALUES\n" + ",\n".join(rows) + "\nON CONFLICT DO NOTHING;\n")

q_rows, o_rows, quiz_q = [], [], {}
for t, v in CONTENT.items():
    for c, qs in v["concepts"].items():
        for i, (text, right, wrong, why, diff) in enumerate(qs):
            qid = uid("question", t, c, str(i))
            quiz_q[(t, c)] = quiz_q.get((t, c), []) + [qid]
            q_rows.append(f"  ('{qid}', '{uid('concept', t, c)}', '{esc(text)}', '{diff}', '{esc(why)}', 10, 30, TRUE)")
            options = wrong[:]
            options.insert(i % 4, right)  # rotate the correct position
            for n, opt in enumerate(options, 1):
                o_rows.append(f"  ('{uid('option', qid, str(n))}', '{qid}', '{esc(opt)}', {n}, {'TRUE' if opt == right else 'FALSE'})")
out.append("INSERT INTO questions (id, concept_id, question_text, difficulty, explanation, points, estimated_time_seconds, is_published) VALUES\n" + ",\n".join(q_rows) + "\nON CONFLICT DO NOTHING;\n")
out.append("INSERT INTO question_options (id, question_id, option_text, option_order, is_correct) VALUES\n" + ",\n".join(o_rows) + "\nON CONFLICT DO NOTHING;\n")

for title, desc, diff, topic, parts in QUIZZES:
    qid = uid("quiz", title)
    topic_sql = f"'{uid('topic', topic)}'" if topic else "NULL"
    out.append(f"INSERT INTO quizzes (id, title, description, grade_id, subject_id, topic_id, difficulty, is_free, time_limit_seconds, pass_percentage, is_published)\n"
               f"VALUES ('{qid}', '{esc(title)}', '{esc(desc)}', {G}, {S}, {topic_sql}, '{diff}', TRUE, 900, 60, TRUE)\nON CONFLICT DO NOTHING;")
    ids = [x for p in parts for x in quiz_q[p]]
    assert len(ids) == 10
    rows = ",\n".join(f"  ('{qid}', '{q}', {n}, 10)" for n, q in enumerate(ids, 1))
    out.append("INSERT INTO quiz_questions (quiz_id, question_id, question_order, points) VALUES\n" + rows + "\nON CONFLICT DO NOTHING;\n")

out.append("COMMIT;")
print("\n".join(out))

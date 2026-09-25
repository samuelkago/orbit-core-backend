#!/usr/bin/env python3
"""Validate Orbit's curriculum-aligned quiz authoring JSON."""

import json
import sys
from pathlib import Path

ALLOWED_DIFFICULTIES = {"easy", "medium", "hard"}
EXPECTED_GRADE_1_SUBJECTS = {
    "CREATIVE_ACT",
    "CRE",
    "ENG",
    "ENV_ACT",
    "HRE",
    "IND_LANG",
    "IRE",
    "KIS",
    "MATH",
}


def fail(message: str) -> None:
    raise ValueError(message)


def required_text(value: object, location: str) -> str:
    if not isinstance(value, str) or not value.strip():
        fail(f"{location} must be non-empty text")
    return value.strip()


def validate(path: Path) -> tuple[int, int]:
    document = json.loads(path.read_text(encoding="utf-8"))
    if document.get("schema_version") != 1:
        fail("schema_version must be 1")
    release = document.get("release")
    if not isinstance(release, dict) or release.get("grade_code") != "G1":
        fail("release.grade_code must be G1")
    required_text(release.get("catalogue_url"), "release.catalogue_url")

    quizzes = document.get("quizzes")
    if not isinstance(quizzes, list) or not quizzes:
        fail("quizzes must be a non-empty array")
    subjects = {quiz.get("subject_code") for quiz in quizzes if isinstance(quiz, dict)}
    if subjects != EXPECTED_GRADE_1_SUBJECTS:
        missing = sorted(EXPECTED_GRADE_1_SUBJECTS - subjects)
        extra = sorted(subjects - EXPECTED_GRADE_1_SUBJECTS)
        fail(f"Grade 1 subject coverage differs; missing={missing}, extra={extra}")

    quiz_keys: set[str] = set()
    question_keys: set[str] = set()
    normalized_questions: set[str] = set()
    total_questions = 0
    for quiz_index, quiz in enumerate(quizzes):
        location = f"quizzes[{quiz_index}]"
        quiz_key = required_text(quiz.get("key"), f"{location}.key")
        if quiz_key in quiz_keys:
            fail(f"duplicate quiz key: {quiz_key}")
        quiz_keys.add(quiz_key)
        required_text(quiz.get("title"), f"{location}.title")
        required_text(quiz.get("description"), f"{location}.description")
        source = quiz.get("source")
        if not isinstance(source, dict):
            fail(f"{location}.source must be an object")
        source_url = required_text(source.get("document_url"), f"{location}.source.document_url")
        if not source_url.startswith("https://kicd.ac.ke/"):
            fail(f"{location} must cite an official kicd.ac.ke source")
        required_text(source.get("document_title"), f"{location}.source.document_title")
        required_text(source.get("source_section"), f"{location}.source.source_section")

        questions = quiz.get("questions")
        if not isinstance(questions, list) or len(questions) != 10:
            fail(f"{location} must contain exactly 10 questions")
        for question_index, question in enumerate(questions):
            q_location = f"{location}.questions[{question_index}]"
            key = required_text(question.get("key"), f"{q_location}.key")
            if key in question_keys:
                fail(f"duplicate global question key: {key}")
            question_keys.add(key)
            for field in ("strand", "sub_strand", "learning_outcome", "concept", "question", "explanation"):
                required_text(question.get(field), f"{q_location}.{field}")
            if question.get("difficulty") not in ALLOWED_DIFFICULTIES:
                fail(f"{q_location}.difficulty is invalid")
            text_key = " ".join(question["question"].lower().split())
            if text_key in normalized_questions:
                fail(f"duplicate normalized question text: {question['question']}")
            normalized_questions.add(text_key)
            options = question.get("options")
            if not isinstance(options, list) or len(options) != 4:
                fail(f"{q_location}.options must contain exactly four choices")
            cleaned_options = [required_text(option, f"{q_location}.options") for option in options]
            if len(set(cleaned_options)) != 4:
                fail(f"{q_location}.options must be distinct")
            answer = question.get("correct_index")
            if not isinstance(answer, int) or isinstance(answer, bool) or answer not in range(4):
                fail(f"{q_location}.correct_index must be an integer from 0 to 3")
            total_questions += 1

    indigenous = next(quiz for quiz in quizzes if quiz["subject_code"] == "IND_LANG")
    if indigenous.get("publishable") is not False or indigenous.get("localization_required") is not True:
        fail("IND_LANG must remain non-publishable until localized to a named language")
    return len(quizzes), total_questions


if __name__ == "__main__":
    target = Path(sys.argv[1] if len(sys.argv) > 1 else "content/quizzes/grade-1-kicd.json")
    try:
        quiz_count, question_count = validate(target)
    except (OSError, json.JSONDecodeError, ValueError) as error:
        print(f"quiz validation failed: {error}", file=sys.stderr)
        raise SystemExit(1)
    print(f"valid: {quiz_count} quizzes, {question_count} questions")

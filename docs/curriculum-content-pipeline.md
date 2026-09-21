# Curriculum and question-content pipeline

## Purpose

This is the working reference for turning Kenyan CBC/CBE curriculum designs into
reviewed Orbit questions and deterministic database seeds. It separates four things
that should never be mixed:

1. **Official curriculum structure** — what a learner is expected to learn.
2. **Authored question content** — original questions aligned to those expectations.
3. **Editorial approval** — evidence that a competent reviewer checked the content.
4. **Database publication** — deterministic records consumed by the application.

KICD is the authority for curriculum scope. Always begin from the current design in
the [KICD curriculum-design repository](https://kicd.ac.ke/cbc-materials/curriculum-designs/regular-curriculum-designs/),
not from the existing demo seed, a search summary, or an AI-generated subject list.
Senior School designs are grouped by learning area on the
[KICD Grade 10 page](https://kicd.ac.ke/cbc-materials/curriculum-designs/grade-ten/).

The files generated in this repository are supplementary learning content. They are
not official KICD publications and must not be described as “KICD approved” unless
formal approval has actually been obtained.

## Canonical curriculum hierarchy

```text
Education level
  └── Grade
      └── Learning area / Subject
          └── Strand
              └── Sub-strand
                  └── Specific learning outcome
                      └── Concept / Skill
                          └── Question
                              └── Quiz
```

Related CBC dimensions—core competencies, values, pertinent and contemporary issues,
suggested learning experiences, and assessment rubrics—describe or tag this hierarchy;
they do not replace it.

### Meaning of each level

| Level | Meaning | Example |
|---|---|---|
| Grade | Learner stage from the official design | Grade 7 |
| Subject | Official learning area name | Mathematics |
| Strand | Broad curriculum domain | Numbers |
| Sub-strand | Teachable unit within a strand | Fractions |
| Learning outcome | Observable capability stated by the design | Compare fractions in different forms |
| Concept | Small assessable knowledge or skill | Equivalent fractions |
| Question | One independently answerable assessment item | Select the fraction equivalent to 2/3 |
| Quiz | Ordered set of reviewed questions | Grade 7 Fractions Practice 01 |

Do not invent a strand or outcome because a question happens to be interesting. Find
the outcome first, then author questions that provide evidence for that outcome.

## Mapping into the current Orbit database

The current database is intentionally smaller than the full source hierarchy:

```text
grades → grade_subjects → subjects
                         ↓
                       topics → concepts → questions → question_options
                                                ↘ quiz_questions ↙
                                                    quizzes
```

Until dedicated `strands`, `sub_strands`, and `learning_outcomes` tables are added,
use this mapping:

| Source field | Current database target |
|---|---|
| Grade | `grades` |
| Subject / learning area | `subjects` + `grade_subjects` |
| Strand | First part of `topics.name` |
| Sub-strand | Second part of `topics.name`, formatted `Strand — Sub-strand` |
| Learning outcome | Preserve in the authoring file; summarize in `concepts.description` |
| Concept / skill | `concepts` |
| Question | `questions` |
| Options | `question_options` |
| Quiz blueprint | `quizzes` + `quiz_questions` |

Example topic name:

```text
Numbers — Fractions
```

This convention is reversible and prevents loss of the strand/sub-strand boundary.
Do not place grade or subject names in the topic name because those already have
foreign keys.

## Stable naming and identifiers

### Codes

- Grades: `G1` through `G12`; reserve `PP1` and `PP2` for pre-primary.
- Subjects: uppercase ASCII identifiers such as `MATH`, `ENG`, `INT_SCI`.
- Authoring question keys: lowercase, stable, and descriptive, for example
  `g7-math-numbers-fractions-equivalent-001`.
- Never reuse a key for a different question, even after retiring the original.

### Names

- Copy official grade, subject, strand, sub-strand, and outcome wording accurately.
- Use one canonical spelling and capitalization everywhere.
- Quiz title pattern: `Grade {n} {Subject}: {Sub-strand} Practice {nn}`.
- Concept names should describe one assessable idea, not an entire term or subject.

### Deterministic UUIDs

Seed generators must derive UUIDv5 values from stable semantic keys:

```text
topic/{grade_code}/{subject_code}/{strand}/{sub_strand}
concept/{topic_key}/{concept_key}
question/{question_key}
option/{question_key}/{option_order}
quiz/{quiz_key}
```

This makes repeated seeding idempotent and lets editorial corrections update records
without creating duplicates.

## Authoring files

Use [question-bank.template.csv](../content/question-bank.template.csv) for questions
and [curriculum.template.yaml](../content/curriculum.template.yaml) for curriculum
structure. Copy templates into grade-specific working files rather than editing the
templates directly.

Recommended layout:

```text
content/
  curriculum/
    g07-math.yaml
    g07-english.yaml
  questions/
    g07-math-fractions.csv
    g07-english-reading.csv
  blueprints/
    g07-math-fractions-practice-01.yaml
  archive/
```

Keep raw source documents outside generated SQL. Store their public URL, title,
publication/revision date, access date, and exact section/page used in the curriculum
YAML.

## Question record contract

Every multiple-choice question must provide:

- Grade, subject, strand, sub-strand, learning outcome, and concept.
- A globally unique and stable `question_key`.
- Original question wording appropriate for the grade.
- Exactly four non-empty, distinct options.
- Exactly one correct option (`A`, `B`, `C`, or `D`).
- An explanation of why the answer is correct—not merely a repetition of it.
- Difficulty, points, and estimated time.
- Source provenance and copyright status.
- Editorial status and reviewer identity before publication.

The current API supports only `multiple_choice`; do not put free-text, matching, or
multi-select items into the import file until the schema and learner UI support them.

### Difficulty rubric

| Difficulty | Learner action |
|---|---|
| Easy | Recall, identify, or perform one familiar step |
| Medium | Apply a concept, connect two ideas, or perform several steps |
| Hard | Analyse an unfamiliar context, justify, evaluate, or combine concepts |

Difficulty is relative to the stated grade and outcome. A Grade 4 “hard” item may be
straightforward for Grade 7.

### Distractor standard

Incorrect options should represent plausible misconceptions, incorrect procedures, or
nearby concepts. Reject distractors that are jokes, obviously different in length or
grammar, duplicates, partly correct, or only wrong because of a trick.

Avoid “all of the above” and “none of the above.” Avoid negative stems such as “Which
is NOT…” unless the outcome genuinely requires discrimination and the negative word is
visually clear.

### Language and accessibility

- Prefer a direct sentence and familiar context.
- Test subject knowledge, not unnecessarily difficult reading.
- Define uncommon terms unless vocabulary knowledge is the outcome.
- Do not rely only on colour, position, or an unavailable image.
- Put units in both the stem and options where ambiguity is possible.
- Use Kenyan names and contexts respectfully without stereotypes.
- For Kiswahili and other languages, require a fluent subject reviewer.

## Quiz blueprint contract

A quiz is not merely the first available questions. Define a blueprint before selecting
items:

```yaml
quiz_key: g07-math-fractions-practice-01
grade_code: G7
subject_code: MATH
strand: Numbers
sub_strand: Fractions
title: "Grade 7 Mathematics: Fractions Practice 01"
question_count: 10
difficulty_mix:
  easy: 4
  medium: 4
  hard: 2
concept_targets:
  equivalent-fractions: 3
  comparing-fractions: 3
  operations-with-fractions: 4
pass_percentage: 60
time_limit_seconds: 900
is_free: true
```

For production, target at least three reviewed questions per concept and avoid using a
question in multiple simultaneously visible quizzes unless deliberate revision is the
goal. The current three-question foundations quizzes are catalogue placeholders, not a
production content target.

## Pipeline

```text
KICD design
  → curriculum extraction
  → curriculum review
  → question brief
  → original question authoring
  → automated validation
  → subject/editor review
  → quiz blueprint assembly
  → deterministic SQL generation
  → disposable-database import test
  → staging smoke test
  → publication
```

### 1. Register the source

Record the official URL and document metadata in the curriculum YAML. Download a
working copy only when permitted, and retain enough page/section information for a
reviewer to find the outcome again.

### 2. Extract curriculum structure

Enter official strands, sub-strands, and learning outcomes without paraphrasing their
meaning. A second reviewer compares the extraction with the source.

### 3. Create a question brief

For each outcome, decide what evidence a learner must provide, likely misconceptions,
allowed vocabulary, calculation range, and whether a diagram or stimulus is required.

### 4. Author original questions

Questions should be newly written. Do not copy questions from textbooks, commercial
revision sites, national examinations, or teacher materials unless Orbit has explicit
permission and the licence/provenance is recorded.

### 5. Run automated validation

The importer must fail on:

- Unknown grade or subject code.
- Missing hierarchy or source fields.
- Duplicate question keys or normalized question text.
- Fewer or more than four options.
- Duplicate/blank options or anything other than one correct option.
- Invalid difficulty, points, time, review status, or URL.
- `approved` content without reviewer and review date.
- Published quiz with missing or unapproved questions.
- Quiz blueprint totals that do not match its question count.

Warnings should cover unusually long text, answer-position imbalance, repeated
distractors, unsupported symbols, and concepts with too few approved questions.

### 6. Review

Use this state machine:

```text
draft → content_review → revision_required → approved → published → retired
```

An author cannot be the only approver of their own question. The reviewer checks
curriculum alignment, correctness, language, age appropriateness, distractors,
explanation, accessibility, and provenance.

### 7. Generate and test

Generation must be deterministic: identical approved inputs produce byte-identical SQL.
Run the SQL twice against a disposable migrated PostgreSQL database and assert that
counts do not change on the second run. Then verify:

- Every published question has four options and one correct option.
- Every published quiz has the blueprint question count.
- Every quiz question belongs to the quiz grade and subject.
- Learner GraphQL responses never expose `is_correct` before answering.
- A complete attempt can be started, answered, and submitted.

### 8. Publish and audit

Deploy first to staging. Save the content release identifier, input-file hash, generator
version, counts, reviewer list, and import timestamp. Production publication should be
reversible by retiring a quiz; avoid deleting attempted questions.

## Suggested release batches

Do not attempt all grades simultaneously. A manageable batch is one subject and grade:

1. Extract all strands, sub-strands, and outcomes for the grade-subject.
2. Review the curriculum map.
3. Author 3–5 questions per concept.
4. Approve enough questions for one 10-question quiz per major sub-strand.
5. Import, test, release, and measure question performance.

Start with the subjects that already have detailed product behaviour—Grade 4
Mathematics or Grade 7 Mathematics—then repeat the same pipeline for another subject.

## Content quality metrics

Track after release:

- Answer rate and skip rate.
- Percentage correct by question and learner cohort.
- Median response time.
- Distractor selection distribution.
- Question exposure count.
- Learner/report flags.
- Difference between intended and observed difficulty.

Questions with near-100% or near-0% correct rates, unused distractors, extreme response
times, or repeated reports should return to review. Metrics diagnose an item; they do
not by themselves prove that an outcome was mastered.

## Definition of done for a grade-subject release

- Current official curriculum source and revision recorded.
- Curriculum hierarchy independently checked.
- All questions pass automated validation.
- All published questions approved by a named reviewer.
- Copyright/provenance field completed.
- Quiz blueprints meet their declared totals and difficulty mix.
- Deterministic generation and double-import tests pass.
- API smoke test passes on staging.
- Release manifest and rollback/retirement plan recorded.


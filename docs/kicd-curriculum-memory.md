# Orbit KICD curriculum memory

## Purpose

This file is the persistent source context for curriculum and quiz authoring in
Orbit. Use it together with `curriculum-content-pipeline.md`. It records what was
verified from the official Kenya Institute of Curriculum Development (KICD)
catalogue, how the designs map to Orbit, and which source must be consulted before
content is published.

This is an alignment guide, not a copy of the KICD designs. Orbit questions must be
original and must never be labelled “KICD approved” unless KICD has formally granted
that status.

## Authority and source order

1. [KICD CBC materials](https://kicd.ac.ke/cbc-materials/)
2. [KICD curriculum designs](https://kicd.ac.ke/cbc-materials/curriculum-designs/)
3. [Regular curriculum designs](https://kicd.ac.ke/cbc-materials/curriculum-designs/regular-curriculum-designs/)
4. The design linked for the exact grade and learning area

The catalogue and linked documents are live publications. Record the document title,
revision printed in the document, URL, access date, and page/section for every content
release. Recheck them before starting a new grade because KICD may revise a design.

Catalogue last checked: **25 September 2026**.

## Regular-design catalogue

| Level | Official design page | Learning areas shown by KICD |
|---|---|---|
| Pre-Primary | [Pre-Primary](https://kicd.ac.ke/cbc-materials/pre-primary/) | Language Activities; Mathematical Activities; Creative Activities; Environmental Activities; CRE, HRE, or IRE |
| Grades 1–3 | [Lower Primary](https://kicd.ac.ke/cbc-materials/lower-primary/) | Creative Activities; CRE; English Activities; Environmental Activities; HRE; Indigenous Languages; IRE; Kiswahili; Mathematics |
| Grade 4 | [Grade Four](https://kicd.ac.ke/cbc-materials/grade-four/) | Agriculture; Arabic; Creative Arts; CRE; English; French; German; HRE; Indigenous Language; IRE; Kiswahili; Mandarin; Mathematics; Science and Technology; Social Studies |
| Grade 5 | [Grade Five](https://kicd.ac.ke/cbc-materials/grade-five/) | Same catalogue headings as Grade 4 |
| Grade 6 | [Grade Six](https://kicd.ac.ke/cbc-materials/grade-six/) | Same catalogue headings as Grade 4 |
| Grade 7 | [Grade Seven](https://kicd.ac.ke/cbc-materials/grade-seven/) | Agriculture; Arabic; Creative Arts; CRE; English; French; German; HRE; Indigenous Language; Integrated Science; IRE; Kiswahili; Mandarin; Mathematics; Pre-Technical Studies; Social Studies |
| Grade 8 | [Grade Eight](https://kicd.ac.ke/cbc-materials/grade-eight/) | Same catalogue headings as Grade 7 |
| Grade 9 | [Grade Nine](https://kicd.ac.ke/cbc-materials/grade-nine/) | Same catalogue headings as Grade 7 |
| Grade 10 | [Grade Ten](https://kicd.ac.ke/cbc-materials/grade-ten/) | 39 learning-area designs grouped under Applied Sciences, Arts & Sports, Foreign Languages, Humanities, Languages, Pure Sciences, Religious Education, and Technical Studies |
| Grade 11 | [Grade Eleven](https://kicd.ac.ke/cbc-materials/grade-eleven/) | Same 39 learning areas as Grade 10 |
| Grade 12 | [Grade Twelve](https://kicd.ac.ke/cbc-materials/grade-twelve/) | Same 39 learning areas as Grade 10 |

The catalogue includes optional and alternative learning areas. A heading appearing on
a grade page does not mean every learner takes it. In particular, CRE, HRE, and IRE are
separate Religious Education alternatives. Do not combine their questions into a
generic Religious Education quiz. Foreign and indigenous languages must be scoped to
the actual language before learner-facing questions are published.

## Canonical active subject mapping

The application mapping is defined by migration
`0023_align_all_kicd_subject_mappings.sql`. Rows retained for historical foreign keys
with `grade_subjects.is_active = false` are not part of the current catalogue.

| Grade band | Active learning areas |
|---|---|
| PP1–PP2 | Language Activities; Mathematics; Creative Activities; Environmental Activities; CRE; HRE; IRE |
| Grades 1–3 | Creative Activities; CRE; English; Environmental Activities; HRE; Indigenous Languages; IRE; Kiswahili; Mathematics |
| Grades 4–6 | Agriculture; Arabic; Creative Arts; CRE; English; French; German; HRE; Indigenous Language; IRE; Kiswahili; Mandarin Chinese; Mathematics; Science and Technology; Social Studies |
| Grades 7–9 | Agriculture; Arabic; Creative Arts; CRE; English; French; German; HRE; Indigenous Language; Integrated Science; IRE; Kiswahili; Mandarin Chinese; Mathematics; Pre-Technical Studies; Social Studies |
| Grades 10–12 | Agriculture; Arabic; Aviation; Biology; Building Construction; Business Studies; Chemistry; CRE; Community Service Learning; Computer Studies; Core Mathematics; Electricity; English; Essential Mathematics; Fasihi ya Kiswahili; Fine Arts; French; General Science; Geography; German; HRE; History and Citizenship; Home Science; ICT; Indigenous Languages; IRE; Kiswahili; Literature in English; Mandarin Chinese; Marine and Fisheries Technology; Media Technology; Metalwork; Music and Dance; Physical Education; Physics; Power Mechanics; Sports and Recreation; Theatre and Film; Woodwork |

The Senior School category headings are navigation groups, not subjects. Never create
subjects named “Applied Sciences”, “Pure Sciences”, “Arts & Sports”, “Humanities”, or
“Technical Studies” merely because they are headings on the KICD page.

## Verified Lower Primary source set

The KICD Lower Primary page currently embeds these revised documents:

| Orbit code | KICD learning area | Embedded document title | Source |
|---|---|---|---|
| `CREATIVE_ACT` | Creative Activities | Creative Activities, IL G1-3 - Revised | [KICD Lower Primary](https://kicd.ac.ke/cbc-materials/lower-primary/) |
| `CRE` | CRE | Grade 1-3 CRE - Revised | [KICD Lower Primary](https://kicd.ac.ke/cbc-materials/lower-primary/) |
| `ENG` | English Activities | Grade 1-3 English Activities - Revised Sept | [KICD Lower Primary](https://kicd.ac.ke/cbc-materials/lower-primary/) |
| `ENV_ACT` | Environmental Activities | Grade 1-3 Environmental Activities-Revised | [KICD Lower Primary](https://kicd.ac.ke/cbc-materials/lower-primary/) |
| `HRE` | HRE | Grade 1-3 HRE | [KICD Lower Primary](https://kicd.ac.ke/cbc-materials/lower-primary/) |
| `IND_LANG` | Indigenous Languages | Creative Activities, IL G1-3 - Revised | [KICD Lower Primary](https://kicd.ac.ke/cbc-materials/lower-primary/) |
| `IRE` | IRE | Grade 1-3 IRE - Revised | [KICD Lower Primary](https://kicd.ac.ke/cbc-materials/lower-primary/) |
| `KIS` | Kiswahili | Grade 1-3 Kiswahili - Revised | [KICD Lower Primary](https://kicd.ac.ke/cbc-materials/lower-primary/) |
| `MATH` | Mathematics | Grade 1-3 Mathematics - Revised | [KICD Lower Primary](https://kicd.ac.ke/cbc-materials/lower-primary/) |

The revised English design is marked first published in 2017 and revised in 2024. Its
Grade 1 strands are Listening and Speaking, Reading, Language Use, and Writing. The
revised Environmental Activities design is marked revised in 2024; its Grade 1 strands
are Social Environment, Natural Environment, and Resources in Our Environment.

## Grade 1 release rules

- The canonical authoring file is `content/quizzes/grade-1-kicd.json`.
- Each quiz contains exactly 10 original multiple-choice questions.
- Each question contains four distinct options and exactly one answer index.
- Source fields establish curriculum alignment; they do not imply that question wording
  was copied from KICD.
- Indigenous Language questions are only a framework until localized and reviewed in a
  named Kenyan language. They must remain unpublished in production before that review.
- CRE, HRE, and IRE content requires a competent reviewer from the relevant faith.
- Kiswahili content requires a fluent Kiswahili reviewer.
- Automated validation proves structural consistency, not pedagogical approval.

## Content-memory checklist

Before authoring or revising a question, retain these facts in working context:

1. Exact grade and official learning-area name.
2. Strand, sub-strand, and specific learning outcome from the current design.
3. Age-appropriate vocabulary and expected response mode.
4. Four plausible and mutually exclusive options.
5. One defensible answer and a useful explanation.
6. Original wording; never copy an assessment item from the design or a textbook.
7. Source URL, source title, revision, access date, and section/page.
8. Review state and any localization or subject-review requirement.

If the source cannot be verified, keep the item in draft and do not seed it as
published learner content.

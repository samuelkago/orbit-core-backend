//! Deterministic coaching. Always available, so the learner gets useful feedback even
//! when the AI service is slow or down.

use std::collections::BTreeMap;

use super::{CoachFacts, CoachingContent};

const MAX_FOCUS: usize = 3;
const MAX_TIPS: usize = 3;

pub fn coach(f: &CoachFacts) -> CoachingContent {
    // concept -> (correct, total)
    let mut by_concept: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    for q in &f.questions {
        let entry = by_concept.entry(q.concept.as_str()).or_default();
        entry.1 += 1;
        if q.correct {
            entry.0 += 1;
        }
    }

    let strengths: Vec<String> = by_concept
        .iter()
        .filter(|(_, (c, t))| c == t)
        .map(|(name, (_, t))| format!("{name}: all {t} correct"))
        .take(MAX_FOCUS)
        .collect();

    let mut weak: Vec<(&str, (u32, u32))> = by_concept.iter().filter(|(_, (c, t))| c < t).map(|(n, v)| (*n, *v)).collect();
    // Weakest ratio first.
    weak.sort_by(|a, b| {
        let ra = f64::from(a.1 .0) / f64::from(a.1 .1);
        let rb = f64::from(b.1 .0) / f64::from(b.1 .1);
        ra.partial_cmp(&rb).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(b.0))
    });
    let focus_areas: Vec<String> =
        weak.iter().take(MAX_FOCUS).map(|(name, (c, t))| format!("{name}: {c} of {t} correct")).collect();

    let tips: Vec<String> = f
        .questions
        .iter()
        .filter(|q| !q.correct)
        .take(MAX_TIPS)
        .map(|q| match (&q.explanation, q.skipped) {
            (Some(why), _) if !why.trim().is_empty() => format!("{} {}", short(&q.question, 90), why.trim()),
            (_, true) => format!("{} You skipped this one. The answer was “{}”.", short(&q.question, 90), q.correct_answer),
            _ => format!("{} The answer was “{}”.", short(&q.question, 90), q.correct_answer),
        })
        .collect();

    CoachingContent {
        headline: headline(f),
        strengths,
        focus_areas,
        tips,
        next_step: next_step(f, weak.first().map(|(n, _)| *n)),
    }
}

fn headline(f: &CoachFacts) -> String {
    let base = if f.percentage >= 90.0 {
        "Outstanding work!"
    } else if f.passed && f.percentage >= 70.0 {
        "Strong result!"
    } else if f.passed {
        "You passed. Nice job!"
    } else if f.percentage >= 40.0 {
        "Good effort. You're getting close."
    } else {
        "Every expert starts here. Let's build on it."
    };
    match f.previous_best {
        Some(prev) if f.percentage > prev + 0.5 => format!("{base} Up from {}%.", prev.round()),
        _ => base.to_string(),
    }
}

fn next_step(f: &CoachFacts, weakest: Option<&str>) -> String {
    match (f.passed, weakest) {
        (true, None) => "Perfect score. Try the next quiz and challenge yourself.".into(),
        (true, Some(c)) => format!("You passed. Revisit “{c}” briefly, then move on to a new quiz."),
        (false, Some(c)) => format!("Review “{c}” first, then retake this quiz. You need {}% to pass.", f.pass_percentage),
        (false, None) => format!("Retake the quiz. You need {}% to pass.", f.pass_percentage),
    }
}

fn short(text: &str, max: usize) -> String {
    let t = text.trim();
    if t.chars().count() <= max {
        return t.to_string();
    }
    let cut: String = t.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coaching::CoachQuestion;

    fn q(concept: &str, correct: bool, why: Option<&str>) -> CoachQuestion {
        CoachQuestion {
            concept: concept.into(),
            question: format!("A question about {concept}?"),
            correct,
            skipped: false,
            chosen: Some("x".into()),
            correct_answer: "y".into(),
            explanation: why.map(String::from),
        }
    }

    fn facts(percentage: f64, passed: bool, questions: Vec<CoachQuestion>) -> CoachFacts {
        CoachFacts {
            quiz_title: "Quiz".into(),
            percentage,
            pass_percentage: 50,
            passed,
            previous_best: None,
            questions,
            mastery: vec![],
        }
    }

    #[test]
    fn splits_strengths_and_focus_and_explains_misses() {
        let c = coach(&facts(
            50.0,
            true,
            vec![q("Fractions", true, None), q("Fractions", true, None), q("Decimals", false, Some("Line up the points.")), q("Decimals", true, None)],
        ));
        assert_eq!(c.strengths, ["Fractions: all 2 correct"]);
        assert_eq!(c.focus_areas, ["Decimals: 1 of 2 correct"]);
        assert!(c.tips[0].contains("Line up the points."));
        assert!(c.next_step.contains("Decimals"));
    }

    #[test]
    fn perfect_score_has_no_focus_areas() {
        let c = coach(&facts(100.0, true, vec![q("A", true, None)]));
        assert!(c.focus_areas.is_empty() && c.tips.is_empty());
        assert!(c.headline.starts_with("Outstanding"));
    }

    #[test]
    fn failing_learner_is_told_the_pass_mark() {
        let c = coach(&facts(25.0, false, vec![q("A", false, None), q("A", false, None)]));
        assert!(c.next_step.contains("50%"));
    }

    #[test]
    fn improvement_is_celebrated() {
        let mut f = facts(80.0, true, vec![q("A", true, None)]);
        f.previous_best = Some(60.0);
        assert!(coach(&f).headline.contains("Up from 60%"));
    }
}

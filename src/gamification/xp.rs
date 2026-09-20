//! XP award rules. Pure functions, no I/O.

use serde::{Deserialize, Serialize};

pub const XP_PER_CORRECT_ANSWER: i32 = 10;
pub const XP_QUIZ_COMPLETED: i32 = 25;
pub const XP_PERFECT_QUIZ: i32 = 50;

pub const EVENT_CORRECT_ANSWER: &str = "correct_answer";
pub const EVENT_QUIZ_COMPLETED: &str = "quiz_completed";
pub const EVENT_PERFECT_QUIZ: &str = "perfect_quiz";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct XpBreakdown {
    pub correct_answers_xp: i32,
    pub completion_bonus: i32,
    pub perfect_bonus: i32,
    pub total: i32,
}

/// * +10 XP per correct answer
/// * +25 XP for completing (submitting) a quiz
/// * +50 XP bonus when every question was answered correctly
pub fn calculate(correct_answers: i32, total_questions: i32) -> XpBreakdown {
    let correct_answers_xp = correct_answers.max(0) * XP_PER_CORRECT_ANSWER;
    let completion_bonus = XP_QUIZ_COMPLETED;
    let perfect = total_questions > 0 && correct_answers == total_questions;
    let perfect_bonus = if perfect { XP_PERFECT_QUIZ } else { 0 };
    XpBreakdown {
        correct_answers_xp,
        completion_bonus,
        perfect_bonus,
        total: correct_answers_xp + completion_bonus + perfect_bonus,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_of_ten_is_105() {
        assert_eq!(calculate(8, 10).total, 105);
    }

    #[test]
    fn perfect_quiz_is_175() {
        let x = calculate(10, 10);
        assert_eq!(x.total, 175);
        assert_eq!(x.perfect_bonus, 50);
    }

    #[test]
    fn zero_correct_still_earns_completion() {
        assert_eq!(calculate(0, 10).total, 25);
    }

    #[test]
    fn empty_quiz_is_never_perfect() {
        assert_eq!(calculate(0, 0).perfect_bonus, 0);
    }
}

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{types::Json, FromRow};
use uuid::Uuid;

use crate::{
    gamification::{level::LevelProgress, xp::XpBreakdown},
    question::model::{Difficulty, OptionRecord},
};

pub const STATUS_IN_PROGRESS: &str = "in_progress";
pub const STATUS_SUBMITTED: &str = "submitted";

#[derive(Debug, Clone, FromRow)]
pub struct QuizRecord {
    pub id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub grade_id: Uuid,
    pub subject_id: Uuid,
    pub topic_id: Option<Uuid>,
    pub difficulty: String,
    pub is_free: bool,
    pub time_limit_seconds: Option<i32>,
    pub pass_percentage: i32,
    pub is_published: bool,
    pub archived_at: Option<DateTime<Utc>>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub question_count: i64,
}

/// A question as placed in a quiz (joined with quiz_questions + concept name).
#[derive(Debug, Clone, FromRow)]
pub struct QuizQuestionRecord {
    pub question_id: Uuid,
    pub question_order: i32,
    pub points: i32,
    pub concept_id: Uuid,
    pub concept_name: String,
    pub question_text: String,
    pub question_type: String,
    pub difficulty: String,
    pub explanation: Option<String>,
    pub estimated_time_seconds: Option<i32>,
}

#[derive(Debug, Clone, FromRow)]
pub struct AttemptRecord {
    pub id: Uuid,
    pub quiz_id: Uuid,
    pub user_id: Uuid,
    pub status: String,
    pub started_at: DateTime<Utc>,
    pub submitted_at: Option<DateTime<Utc>>,
    pub total_questions: i32,
    pub answered_questions: i32,
    pub correct_answers: i32,
    pub score: i32,
    pub percentage: f64,
    pub earned_xp: i32,
    pub time_spent_seconds: i32,
    pub result_summary: Option<Json<ResultSummary>>,
}

impl AttemptRecord {
    pub fn is_submitted(&self) -> bool {
        self.status == STATUS_SUBMITTED
    }
}

/// Lightweight latest-attempt projection used by catalogue clients.
#[derive(Debug, Clone, FromRow)]
pub struct QuizProgressRecord {
    pub quiz_id: Uuid,
    pub attempt_id: Uuid,
    pub status: String,
    pub answered_questions: i32,
    pub total_questions: i32,
    pub percentage: f64,
    pub passed: bool,
    pub attempt_count: i64,
}

#[derive(Debug, Clone, FromRow)]
pub struct AnswerRecord {
    pub id: Uuid,
    pub attempt_id: Uuid,
    pub question_id: Uuid,
    pub selected_option_id: Option<Uuid>,
    pub is_correct: Option<bool>,
    pub points_awarded: i32,
    pub time_spent_seconds: Option<i32>,
    pub answered_at: DateTime<Utc>,
}

/// Immutable snapshot stored with the attempt at submission time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultSummary {
    pub xp: XpBreakdown,
    pub level_before: i32,
    pub level_after: i32,
    pub total_xp_after: i64,
    pub streak_current: i32,
    pub streak_longest: i32,
    pub mastery_changes: Vec<MasteryChange>,
}

impl ResultSummary {
    pub fn level_progress(&self) -> LevelProgress {
        crate::gamification::level::progress(self.total_xp_after)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasteryChange {
    pub concept_id: Uuid,
    pub concept_name: String,
    pub before: Option<f64>,
    pub after: f64,
}

// ---- commands & filters ---------------------------------------------------------

#[derive(Debug, Clone)]
pub struct CreateQuizCmd {
    pub title: String,
    pub description: Option<String>,
    pub grade_id: Uuid,
    pub subject_id: Uuid,
    pub topic_id: Option<Uuid>,
    pub difficulty: Difficulty,
    pub is_free: bool,
    pub time_limit_seconds: Option<i32>,
    pub pass_percentage: Option<i32>,
    pub question_ids: Vec<Uuid>,
    pub publish: bool,
}

#[derive(Debug, Clone, Default)]
pub struct QuizFilter {
    pub grade_id: Option<Uuid>,
    pub subject_id: Option<Uuid>,
    pub subject_ids: Option<Vec<Uuid>>,
    pub topic_id: Option<Uuid>,
    /// `Some(true)` for learners; admins may pass `None` to see everything.
    pub is_published: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct AnswerCmd {
    pub attempt_id: Uuid,
    pub question_id: Uuid,
    pub option_id: Uuid,
    pub time_spent_seconds: Option<i32>,
}

// ---- service outputs --------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct QuestionWithOptions {
    pub question: QuizQuestionRecord,
    pub options: Vec<OptionRecord>,
}

#[derive(Debug, Clone)]
pub struct AnswerOutcome {
    pub question_id: Uuid,
    pub selected_option_id: Option<Uuid>,
    pub is_correct: bool,
    pub correct_option_id: Uuid,
    pub explanation: Option<String>,
    pub points_awarded: i32,
    pub answered_questions: i32,
    pub total_questions: i32,
}

#[derive(Debug, Clone)]
pub struct ReviewItem {
    pub question: QuizQuestionRecord,
    pub options: Vec<OptionRecord>,
    pub selected_option_id: Option<Uuid>,
    pub is_correct: bool,
    pub points_awarded: i32,
}

#[derive(Debug, Clone)]
pub struct QuizOutcome {
    pub attempt: AttemptRecord,
    pub quiz: QuizRecord,
    pub passed: bool,
    pub summary: ResultSummary,
    pub review: Vec<ReviewItem>,
}

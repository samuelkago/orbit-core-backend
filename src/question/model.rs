use async_graphql::Enum;
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub fn as_str(self) -> &'static str {
        match self {
            Difficulty::Easy => "easy",
            Difficulty::Medium => "medium",
            Difficulty::Hard => "hard",
        }
    }

    pub fn from_db(s: &str) -> AppResult<Self> {
        match s {
            "easy" => Ok(Difficulty::Easy),
            "medium" => Ok(Difficulty::Medium),
            "hard" => Ok(Difficulty::Hard),
            other => Err(AppError::Internal(format!("unknown difficulty in database: {other}"))),
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct QuestionRecord {
    pub id: Uuid,
    pub concept_id: Uuid,
    pub question_text: String,
    pub question_type: String,
    pub difficulty: String,
    pub explanation: Option<String>,
    pub points: i32,
    pub estimated_time_seconds: Option<i32>,
    pub is_published: bool,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Includes `is_correct`. Only ever mapped to admin types or post-submission reviews.
#[derive(Debug, Clone, FromRow)]
pub struct OptionRecord {
    pub id: Uuid,
    pub question_id: Uuid,
    pub option_text: String,
    pub option_order: i32,
    pub is_correct: bool,
}

#[derive(Debug, Clone)]
pub struct OptionCmd {
    pub text: String,
    pub is_correct: bool,
}

#[derive(Debug, Clone)]
pub struct CreateQuestionCmd {
    pub concept_id: Uuid,
    pub question_text: String,
    pub difficulty: Difficulty,
    pub explanation: Option<String>,
    pub points: Option<i32>,
    pub estimated_time_seconds: Option<i32>,
    pub options: Vec<OptionCmd>,
    pub publish: bool,
}

#[derive(Debug, Clone, Default)]
pub struct QuestionFilter {
    pub concept_id: Option<Uuid>,
    pub is_published: Option<bool>,
}

//! Personalised feedback on a finished quiz.
//!
//! ```text
//! requestQuizCoaching ──> rule-based coaching (instant, stored)
//!                    └──> background task ──> forge /coach (Ollama) ──> upgrade row to source = 'ai'
//! quizCoaching        ──> poll the stored row
//! ```
//!
//! The learner never waits on the model and never sees an error because it is down.

pub mod rules;
pub mod service;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{types::Json, FromRow};
use uuid::Uuid;

/// What the learner reads. Short lists, plain strings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoachingContent {
    pub headline: String,
    pub strengths: Vec<String>,
    pub focus_areas: Vec<String>,
    pub tips: Vec<String>,
    pub next_step: String,
}

#[derive(Debug, Clone, FromRow)]
pub struct CoachingRecord {
    pub attempt_id: Uuid,
    pub source: String,
    pub ai_status: String,
    pub content: Json<CoachingContent>,
    pub model: Option<String>,
    pub updated_at: DateTime<Utc>,
}

/// Facts about one attempt, shared by the rule engine and (as JSON) the AI service.
#[derive(Debug, Clone, Serialize)]
pub struct CoachFacts {
    pub quiz_title: String,
    pub percentage: f64,
    pub pass_percentage: i32,
    pub passed: bool,
    /// Best percentage from the learner's earlier submitted attempts at this quiz.
    pub previous_best: Option<f64>,
    pub questions: Vec<CoachQuestion>,
    pub mastery: Vec<CoachMastery>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CoachQuestion {
    pub concept: String,
    pub question: String,
    pub correct: bool,
    pub skipped: bool,
    pub chosen: Option<String>,
    pub correct_answer: String,
    pub explanation: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CoachMastery {
    pub concept: String,
    pub before: Option<f64>,
    pub after: f64,
}

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

/// Mastery joined with concept/topic/subject names, for display.
#[derive(Debug, Clone, FromRow)]
pub struct MasteryDetail {
    pub concept_id: Uuid,
    pub concept_name: String,
    pub topic_id: Uuid,
    pub topic_name: String,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub mastery_score: f64,
    pub attempts: i32,
    pub correct_attempts: i32,
    pub incorrect_attempts: i32,
    pub last_score: Option<f64>,
    pub best_score: Option<f64>,
    pub last_attempted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, FromRow)]
pub struct SubjectMastery {
    pub subject_id: Uuid,
    pub subject_name: String,
    pub mastery_percent: f64,
    pub concepts_practiced: i64,
}

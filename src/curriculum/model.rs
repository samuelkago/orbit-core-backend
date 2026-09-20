use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct Grade {
    pub id: Uuid,
    pub name: String,
    pub code: String,
    pub level_number: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct Subject {
    pub id: Uuid,
    pub name: String,
    pub code: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct Topic {
    pub id: Uuid,
    pub grade_id: Uuid,
    pub subject_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct Concept {
    pub id: Uuid,
    pub topic_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CreateGradeCmd {
    pub name: String,
    pub code: String,
    pub level_number: i32,
}

#[derive(Debug, Clone)]
pub struct CreateSubjectCmd {
    pub name: String,
    pub code: String,
    pub description: Option<String>,
    /// Optionally offer the new subject in these grades immediately.
    pub grade_ids: Vec<Uuid>,
}

#[derive(Debug, Clone)]
pub struct CreateTopicCmd {
    pub grade_id: Uuid,
    pub subject_id: Uuid,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CreateConceptCmd {
    pub topic_id: Uuid,
    pub name: String,
    pub description: Option<String>,
}

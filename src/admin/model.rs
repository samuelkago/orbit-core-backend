use chrono::{DateTime, NaiveDate, Utc};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct StudentSummary {
    pub id: Uuid,
    pub email: String,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub status: String,
    pub account_tier: String,
    pub premium_expires_at: Option<DateTime<Utc>>,
    pub total_xp: i64,
    pub current_level: i32,
    pub grade_id: Option<Uuid>,
    pub grade_name: Option<String>,
    pub onboarding_completed: bool,
    pub attempt_count: i64,
    pub completed_attempts: i64,
    pub average_score: f64,
    pub total_paid: i64,
    pub last_activity_at: Option<DateTime<Utc>>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct StudentSubject {
    pub id: Uuid,
    pub name: String,
    pub code: String,
}

#[derive(Debug, Clone, FromRow)]
pub struct StudentAttempt {
    pub id: Uuid,
    pub quiz_id: Uuid,
    pub quiz_title: String,
    pub status: String,
    pub percentage: f64,
    pub correct_answers: i32,
    pub total_questions: i32,
    pub earned_xp: i32,
    pub time_spent_seconds: i32,
    pub started_at: DateTime<Utc>,
    pub submitted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, FromRow)]
pub struct AdminPayment {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub user_email: String,
    pub user_name: Option<String>,
    pub reference: String,
    pub amount: i64,
    pub currency: String,
    pub status: String,
    pub product_type: String,
    pub resource_id: Option<Uuid>,
    pub resource_title: Option<String>,
    pub paid_at: Option<DateTime<Utc>>,
    pub subscription_ends_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct StudentMastery {
    pub concept_id: Uuid,
    pub concept_name: String,
    pub subject_name: String,
    pub mastery_score: f64,
    pub attempts: i32,
    pub correct_attempts: i32,
    pub last_attempted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, FromRow)]
pub struct AdminMetrics {
    pub total_students: i64,
    pub new_students_7d: i64,
    pub new_students_30d: i64,
    pub active_students_7d: i64,
    pub active_students_30d: i64,
    pub premium_students: i64,
    pub onboarding_completed: i64,
    pub total_attempts: i64,
    pub completed_attempts: i64,
    pub average_score: f64,
    pub questions_answered: i64,
    pub correct_answers: i64,
    pub successful_payments: i64,
    pub pending_payments: i64,
    pub total_revenue: i64,
    pub subscription_revenue: i64,
    pub resource_revenue: i64,
    pub grades: i64,
    pub subjects: i64,
    pub questions: i64,
    pub quizzes: i64,
    pub resources: i64,
}

#[derive(Debug, Clone, FromRow)]
pub struct DailyMetric {
    pub date: NaiveDate,
    pub signups: i64,
    pub active_students: i64,
    pub attempts: i64,
    pub revenue: i64,
}

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

/// Full database row, **including the password hash**. Never expose this type
/// through the API; the GraphQL layer maps it to a hash-free `User` type.
#[derive(Debug, Clone, FromRow)]
pub struct UserRecord {
    pub id: Uuid,
    pub email: String,
    pub username: Option<String>,
    pub password_hash: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub display_name: Option<String>,
    pub status: String,
    pub email_verified_at: Option<DateTime<Utc>>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub total_xp: i64,
    pub current_level: i32,
    pub account_tier: String,
    pub premium_expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub struct NewUser {
    pub email: String,
    pub username: Option<String>,
    pub password_hash: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub display_name: String,
}

#[derive(Debug, Clone)]
pub struct RegisterCmd {
    pub email: String,
    pub password: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub username: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LearningProfile {
    pub user_id: Uuid,
    pub grade_id: Uuid,
    pub subject_ids: Vec<Uuid>,
    pub onboarding_completed: bool,
}

/// Public leaderboard projection. Keep this deliberately small so account
/// identity and profile details cannot be exposed by leaderboard queries.
#[derive(Debug, Clone, FromRow)]
pub struct LeaderboardEntry {
    pub username: String,
    pub total_xp: i64,
}

#[derive(Debug, Clone, Copy)]
pub enum LeaderboardPeriod {
    Today,
    ThisWeek,
    Overall,
}

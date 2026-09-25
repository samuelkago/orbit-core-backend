//! GraphQL output types.
//!
//! These are deliberately separate from the database records: the API surface is
//! explicit, and sensitive fields (`password_hash`, `is_correct` for in-progress
//! quizzes) cannot leak by accident. Learner-facing question types simply have no
//! field for the answer key.

use async_graphql::{ComplexObject, Context, Enum, SimpleObject, ID};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use uuid::Uuid;

use super::services;
use crate::{
    admin::model as admin,
    auth::require_auth,
    curriculum::model as cur,
    dashboard as dash,
    error::ApiError,
    gamification::{level::LevelProgress, xp::XpBreakdown as DomainXp},
    learning::model::MasteryDetail,
    payment::service::{
        PaymentCheckout as DomainPaymentCheckout, PaymentConfirmation as DomainPaymentConfirmation,
        ResourcePaymentConfirmation as DomainResourcePaymentConfirmation,
        SubscriptionStatus as DomainSubscriptionStatus,
    },
    question::model::{Difficulty, OptionRecord, QuestionRecord},
    quiz::model::{
        AnswerOutcome, AttemptRecord, MasteryChange as DomainMasteryChange, QuestionWithOptions, QuizOutcome,
        QuizProgressRecord, QuizQuestionRecord, QuizRecord, ReviewItem, STATUS_SUBMITTED,
    },
    resource::model::{
        ResourceDownload as DomainResourceDownload, ResourceUpload as DomainResourceUpload,
        ResourceView as DomainResourceView,
    },
    user::{
        model::{
            LeaderboardEntry as DomainLeaderboardEntry, LeaderboardPeriod as DomainLeaderboardPeriod,
            LearningProfile as DomainLearningProfile, UserRecord,
        },
        service::{AdminOtpChallenge as DomainAdminOtpChallenge, AuthResult},
    },
};

#[derive(SimpleObject)]
pub struct AdminStudent {
    pub id: ID,
    pub email: String,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub status: String,
    pub account_tier: String,
    pub premium_expires_at: Option<DateTime<Utc>>,
    pub total_xp: i64,
    pub current_level: i32,
    pub grade_id: Option<ID>,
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
impl From<admin::StudentSummary> for AdminStudent {
    fn from(v: admin::StudentSummary) -> Self {
        Self {
            id: v.id.into(),
            email: v.email,
            username: v.username,
            display_name: v.display_name,
            status: v.status,
            account_tier: v.account_tier,
            premium_expires_at: v.premium_expires_at,
            total_xp: v.total_xp,
            current_level: v.current_level,
            grade_id: v.grade_id.map(Into::into),
            grade_name: v.grade_name,
            onboarding_completed: v.onboarding_completed,
            attempt_count: v.attempt_count,
            completed_attempts: v.completed_attempts,
            average_score: v.average_score,
            total_paid: v.total_paid,
            last_activity_at: v.last_activity_at,
            last_login_at: v.last_login_at,
            created_at: v.created_at,
        }
    }
}
#[derive(SimpleObject)]
pub struct AdminStudentPage {
    pub items: Vec<AdminStudent>,
    pub total_count: i64,
    pub limit: i32,
    pub offset: i32,
}
#[derive(SimpleObject)]
pub struct AdminStudentSubject {
    pub id: ID,
    pub name: String,
    pub code: String,
}
impl From<admin::StudentSubject> for AdminStudentSubject {
    fn from(v: admin::StudentSubject) -> Self {
        Self { id: v.id.into(), name: v.name, code: v.code }
    }
}
#[derive(SimpleObject)]
pub struct AdminStudentAttempt {
    pub id: ID,
    pub quiz_id: ID,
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
impl From<admin::StudentAttempt> for AdminStudentAttempt {
    fn from(v: admin::StudentAttempt) -> Self {
        Self {
            id: v.id.into(),
            quiz_id: v.quiz_id.into(),
            quiz_title: v.quiz_title,
            status: v.status,
            percentage: v.percentage,
            correct_answers: v.correct_answers,
            total_questions: v.total_questions,
            earned_xp: v.earned_xp,
            time_spent_seconds: v.time_spent_seconds,
            started_at: v.started_at,
            submitted_at: v.submitted_at,
        }
    }
}
#[derive(SimpleObject)]
pub struct AdminStudentMastery {
    pub concept_id: ID,
    pub concept_name: String,
    pub subject_name: String,
    pub mastery_score: f64,
    pub attempts: i32,
    pub correct_attempts: i32,
    pub last_attempted_at: Option<DateTime<Utc>>,
}
impl From<admin::StudentMastery> for AdminStudentMastery {
    fn from(v: admin::StudentMastery) -> Self {
        Self {
            concept_id: v.concept_id.into(),
            concept_name: v.concept_name,
            subject_name: v.subject_name,
            mastery_score: v.mastery_score,
            attempts: v.attempts,
            correct_attempts: v.correct_attempts,
            last_attempted_at: v.last_attempted_at,
        }
    }
}
#[derive(SimpleObject)]
pub struct AdminPayment {
    pub id: ID,
    pub user_id: Option<ID>,
    pub user_email: String,
    pub user_name: Option<String>,
    pub reference: String,
    pub amount: i64,
    pub currency: String,
    pub status: String,
    pub product_type: String,
    pub resource_id: Option<ID>,
    pub resource_title: Option<String>,
    pub paid_at: Option<DateTime<Utc>>,
    pub subscription_ends_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}
impl From<admin::AdminPayment> for AdminPayment {
    fn from(v: admin::AdminPayment) -> Self {
        Self {
            id: v.id.into(),
            user_id: v.user_id.map(Into::into),
            user_email: v.user_email,
            user_name: v.user_name,
            reference: v.reference,
            amount: v.amount,
            currency: v.currency,
            status: v.status,
            product_type: v.product_type,
            resource_id: v.resource_id.map(Into::into),
            resource_title: v.resource_title,
            paid_at: v.paid_at,
            subscription_ends_at: v.subscription_ends_at,
            created_at: v.created_at,
        }
    }
}
#[derive(SimpleObject)]
pub struct AdminPaymentPage {
    pub items: Vec<AdminPayment>,
    pub total_count: i64,
    pub limit: i32,
    pub offset: i32,
}
#[derive(SimpleObject)]
pub struct AdminStudentDetail {
    pub student: AdminStudent,
    pub subjects: Vec<AdminStudentSubject>,
    pub attempts: Vec<AdminStudentAttempt>,
    pub mastery: Vec<AdminStudentMastery>,
    pub payments: Vec<AdminPayment>,
}
#[derive(SimpleObject)]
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
impl From<admin::AdminMetrics> for AdminMetrics {
    fn from(v: admin::AdminMetrics) -> Self {
        Self {
            total_students: v.total_students,
            new_students_7d: v.new_students_7d,
            new_students_30d: v.new_students_30d,
            active_students_7d: v.active_students_7d,
            active_students_30d: v.active_students_30d,
            premium_students: v.premium_students,
            onboarding_completed: v.onboarding_completed,
            total_attempts: v.total_attempts,
            completed_attempts: v.completed_attempts,
            average_score: v.average_score,
            questions_answered: v.questions_answered,
            correct_answers: v.correct_answers,
            successful_payments: v.successful_payments,
            pending_payments: v.pending_payments,
            total_revenue: v.total_revenue,
            subscription_revenue: v.subscription_revenue,
            resource_revenue: v.resource_revenue,
            grades: v.grades,
            subjects: v.subjects,
            questions: v.questions,
            quizzes: v.quizzes,
            resources: v.resources,
        }
    }
}
#[derive(SimpleObject)]
pub struct AdminDailyMetric {
    pub date: NaiveDate,
    pub signups: i64,
    pub active_students: i64,
    pub attempts: i64,
    pub revenue: i64,
}
impl From<admin::DailyMetric> for AdminDailyMetric {
    fn from(v: admin::DailyMetric) -> Self {
        Self {
            date: v.date,
            signups: v.signups,
            active_students: v.active_students,
            attempts: v.attempts,
            revenue: v.revenue,
        }
    }
}
#[derive(SimpleObject)]
pub struct AdminDashboard {
    pub metrics: AdminMetrics,
    pub daily: Vec<AdminDailyMetric>,
}

#[derive(SimpleObject)]
#[graphql(complex)]
pub struct LearningResource {
    pub id: ID,
    pub slug: String,
    pub source_title: String,
    pub description: String,
    pub preview_image_url: String,
    pub price_amount: i64,
    pub currency: String,
    pub grade_id: ID,
    pub subject_id: ID,
    pub academic_year: i16,
    pub school_term: i16,
    pub resource_type: String,
    pub is_published: bool,
    pub has_access: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[ComplexObject]
impl LearningResource {
    async fn grade(&self, ctx: &Context<'_>) -> Result<Grade, ApiError> {
        let id = self.grade_id.parse::<Uuid>().map_err(|_| crate::error::AppError::validation("invalid grade ID"))?;
        Ok(services(ctx).curriculum.grade(id).await?.into())
    }

    async fn subject(&self, ctx: &Context<'_>) -> Result<Subject, ApiError> {
        let id =
            self.subject_id.parse::<Uuid>().map_err(|_| crate::error::AppError::validation("invalid subject ID"))?;
        Ok(services(ctx).curriculum.subject(id).await?.into())
    }
}

#[derive(SimpleObject)]
pub struct LearningResourcePage {
    pub items: Vec<LearningResource>,
    pub total_count: i64,
    pub limit: i32,
    pub offset: i32,
}

impl From<DomainResourceView> for LearningResource {
    fn from(value: DomainResourceView) -> Self {
        let r = value.resource;
        Self {
            id: r.id.into(),
            slug: r.slug,
            source_title: r.source_title,
            description: r.description,
            preview_image_url: r.preview_image_url,
            price_amount: r.price_amount,
            currency: r.currency,
            grade_id: r.grade_id.into(),
            subject_id: r.subject_id.into(),
            academic_year: r.academic_year,
            school_term: r.school_term,
            resource_type: r.resource_type,
            is_published: r.is_published,
            has_access: value.has_access,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(SimpleObject)]
pub struct ResourceDownload {
    pub url: String,
    pub expires_at: DateTime<Utc>,
}

impl From<DomainResourceDownload> for ResourceDownload {
    fn from(value: DomainResourceDownload) -> Self {
        Self { url: value.url, expires_at: value.expires_at }
    }
}

#[derive(SimpleObject)]
pub struct ResourceUpload {
    pub upload_url: String,
    pub object_key: String,
    pub content_type: String,
    pub expires_at: DateTime<Utc>,
}

impl From<DomainResourceUpload> for ResourceUpload {
    fn from(value: DomainResourceUpload) -> Self {
        Self {
            upload_url: value.upload_url,
            object_key: value.object_key,
            content_type: value.content_type,
            expires_at: value.expires_at,
        }
    }
}

#[derive(SimpleObject)]
pub struct PaymentCheckout {
    pub access_code: String,
    pub reference: String,
    pub amount: i64,
    pub currency: String,
}

impl From<DomainPaymentCheckout> for PaymentCheckout {
    fn from(value: DomainPaymentCheckout) -> Self {
        Self {
            access_code: value.access_code,
            reference: value.reference,
            amount: value.amount,
            currency: value.currency,
        }
    }
}

#[derive(SimpleObject)]
pub struct PaymentConfirmation {
    pub reference: String,
    pub status: String,
    pub account_tier: String,
    pub expires_at: Option<DateTime<Utc>>,
}

impl From<DomainPaymentConfirmation> for PaymentConfirmation {
    fn from(value: DomainPaymentConfirmation) -> Self {
        Self {
            reference: value.reference,
            status: value.status,
            account_tier: value.account_tier,
            expires_at: value.expires_at,
        }
    }
}

#[derive(SimpleObject)]
pub struct ResourcePaymentConfirmation {
    pub reference: String,
    pub status: String,
    pub resource_id: ID,
    pub has_access: bool,
    pub download_url: Option<String>,
}

impl From<DomainResourcePaymentConfirmation> for ResourcePaymentConfirmation {
    fn from(value: DomainResourcePaymentConfirmation) -> Self {
        Self {
            reference: value.reference,
            status: value.status,
            resource_id: value.resource_id.into(),
            has_access: value.has_access,
            download_url: value.download_url,
        }
    }
}

#[derive(SimpleObject)]
pub struct SubscriptionStatus {
    pub account_tier: String,
    pub active: bool,
    pub expires_at: Option<DateTime<Utc>>,
}

impl From<DomainSubscriptionStatus> for SubscriptionStatus {
    fn from(value: DomainSubscriptionStatus) -> Self {
        Self { account_tier: value.account_tier, active: value.active, expires_at: value.expires_at }
    }
}

fn diff(s: &str) -> Difficulty {
    Difficulty::from_db(s).unwrap_or(Difficulty::Medium)
}

// =============================================================================
// Auth & user
// =============================================================================

#[derive(SimpleObject)]
pub struct User {
    pub id: ID,
    pub email: String,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub display_name: Option<String>,
    pub roles: Vec<String>,
    pub total_xp: i64,
    pub current_level: i32,
    pub account_tier: String,
    pub premium_expires_at: Option<DateTime<Utc>>,
    pub level: LevelProgressView,
    pub created_at: DateTime<Utc>,
}

impl User {
    pub fn new(u: UserRecord, roles: Vec<String>) -> Self {
        Self {
            level: crate::gamification::level::progress(u.total_xp).into(),
            id: u.id.into(),
            email: u.email,
            username: u.username,
            first_name: u.first_name,
            last_name: u.last_name,
            display_name: u.display_name,
            roles,
            total_xp: u.total_xp,
            current_level: u.current_level,
            account_tier: u.account_tier,
            premium_expires_at: u.premium_expires_at,
            created_at: u.created_at,
        }
    }
}

#[derive(SimpleObject)]
pub struct AuthPayload {
    pub access_token: String,
    pub refresh_token: String,
    /// Access token lifetime in seconds.
    pub expires_in: i64,
    pub user: User,
}

#[derive(SimpleObject)]
pub struct AdminOtpChallenge {
    pub challenge_id: ID,
    pub expires_in: i32,
    pub masked_email: String,
}

impl From<DomainAdminOtpChallenge> for AdminOtpChallenge {
    fn from(value: DomainAdminOtpChallenge) -> Self {
        Self { challenge_id: value.challenge_id.into(), expires_in: value.expires_in, masked_email: value.masked_email }
    }
}

#[derive(SimpleObject)]
pub struct LearningProfile {
    pub user_id: ID,
    pub grade_id: ID,
    pub subject_ids: Vec<ID>,
    pub onboarding_completed: bool,
}

/// The intentionally minimal public identity shown on the leaderboard.
#[derive(SimpleObject)]
pub struct LeaderboardEntry {
    pub username: String,
    pub total_xp: i64,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum LeaderboardPeriod {
    Today,
    ThisWeek,
    Overall,
}

impl From<LeaderboardPeriod> for DomainLeaderboardPeriod {
    fn from(value: LeaderboardPeriod) -> Self {
        match value {
            LeaderboardPeriod::Today => Self::Today,
            LeaderboardPeriod::ThisWeek => Self::ThisWeek,
            LeaderboardPeriod::Overall => Self::Overall,
        }
    }
}

impl From<DomainLeaderboardEntry> for LeaderboardEntry {
    fn from(value: DomainLeaderboardEntry) -> Self {
        Self { username: value.username, total_xp: value.total_xp }
    }
}

impl From<DomainLearningProfile> for LearningProfile {
    fn from(value: DomainLearningProfile) -> Self {
        Self {
            user_id: value.user_id.into(),
            grade_id: value.grade_id.into(),
            subject_ids: value.subject_ids.into_iter().map(Into::into).collect(),
            onboarding_completed: value.onboarding_completed,
        }
    }
}

impl From<AuthResult> for AuthPayload {
    fn from(r: AuthResult) -> Self {
        Self {
            access_token: r.tokens.access_token,
            refresh_token: r.tokens.refresh_token,
            expires_in: r.tokens.access_expires_in,
            user: User::new(r.user, r.roles),
        }
    }
}

// =============================================================================
// Curriculum
// =============================================================================

#[derive(SimpleObject)]
pub struct Grade {
    pub id: ID,
    pub name: String,
    pub code: String,
    pub level_number: i32,
    pub created_at: DateTime<Utc>,
}

impl From<cur::Grade> for Grade {
    fn from(g: cur::Grade) -> Self {
        Self { id: g.id.into(), name: g.name, code: g.code, level_number: g.level_number, created_at: g.created_at }
    }
}

#[derive(SimpleObject)]
pub struct Subject {
    pub id: ID,
    pub name: String,
    pub code: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl From<cur::Subject> for Subject {
    fn from(s: cur::Subject) -> Self {
        Self { id: s.id.into(), name: s.name, code: s.code, description: s.description, created_at: s.created_at }
    }
}

#[derive(SimpleObject)]
pub struct Topic {
    pub id: ID,
    pub grade_id: ID,
    pub subject_id: ID,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl From<cur::Topic> for Topic {
    fn from(t: cur::Topic) -> Self {
        Self {
            id: t.id.into(),
            grade_id: t.grade_id.into(),
            subject_id: t.subject_id.into(),
            name: t.name,
            description: t.description,
            created_at: t.created_at,
        }
    }
}

#[derive(SimpleObject)]
pub struct Concept {
    pub id: ID,
    pub topic_id: ID,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl From<cur::Concept> for Concept {
    fn from(c: cur::Concept) -> Self {
        Self {
            id: c.id.into(),
            topic_id: c.topic_id.into(),
            name: c.name,
            description: c.description,
            created_at: c.created_at,
        }
    }
}

// =============================================================================
// Quizzes & questions (learner-safe)
// =============================================================================

#[derive(SimpleObject)]
#[graphql(complex)]
pub struct Quiz {
    pub id: ID,
    pub title: String,
    pub description: Option<String>,
    pub grade_id: ID,
    pub subject_id: ID,
    pub topic_id: Option<ID>,
    pub difficulty: Difficulty,
    pub is_free: bool,
    pub time_limit_seconds: Option<i32>,
    pub pass_percentage: i32,
    pub is_published: bool,
    pub question_count: i32,
    pub created_at: DateTime<Utc>,
    #[graphql(skip)]
    uuid: Uuid,
}

#[derive(SimpleObject)]
pub struct QuizPage {
    pub items: Vec<Quiz>,
    pub total_count: i64,
    pub limit: i32,
    pub offset: i32,
}

impl From<QuizRecord> for Quiz {
    fn from(q: QuizRecord) -> Self {
        Self {
            uuid: q.id,
            id: q.id.into(),
            title: q.title,
            description: q.description,
            grade_id: q.grade_id.into(),
            subject_id: q.subject_id.into(),
            topic_id: q.topic_id.map(ID::from),
            difficulty: diff(&q.difficulty),
            is_free: q.is_free,
            time_limit_seconds: q.time_limit_seconds,
            pass_percentage: q.pass_percentage,
            is_published: q.is_published,
            question_count: q.question_count as i32,
            created_at: q.created_at,
        }
    }
}

#[ComplexObject]
impl Quiz {
    /// Questions in order. Options never include the answer key.
    async fn questions(&self, ctx: &Context<'_>) -> Result<Vec<LearnerQuestion>, ApiError> {
        require_auth(ctx)?;
        Ok(services(ctx).quizzes.questions_with_options(self.uuid).await?.into_iter().map(Into::into).collect())
    }
}

/// A question as seen while taking a quiz. There is intentionally no `isCorrect`.
#[derive(SimpleObject)]
pub struct LearnerQuestion {
    pub id: ID,
    pub concept_id: ID,
    pub order: i32,
    pub question_text: String,
    pub question_type: String,
    pub difficulty: Difficulty,
    pub points: i32,
    pub estimated_time_seconds: Option<i32>,
    pub options: Vec<LearnerOption>,
}

#[derive(SimpleObject)]
pub struct LearnerOption {
    pub id: ID,
    pub option_text: String,
    pub option_order: i32,
}

impl From<QuestionWithOptions> for LearnerQuestion {
    fn from(qw: QuestionWithOptions) -> Self {
        let q = qw.question;
        Self {
            id: q.question_id.into(),
            concept_id: q.concept_id.into(),
            order: q.question_order,
            question_text: q.question_text,
            question_type: q.question_type,
            difficulty: diff(&q.difficulty),
            points: q.points,
            estimated_time_seconds: q.estimated_time_seconds,
            options: qw
                .options
                .into_iter()
                .map(|o| LearnerOption { id: o.id.into(), option_text: o.option_text, option_order: o.option_order })
                .collect(),
        }
    }
}

// =============================================================================
// Attempts & results
// =============================================================================

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum AttemptStatus {
    InProgress,
    Submitted,
}

#[derive(SimpleObject)]
pub struct QuizProgress {
    pub quiz_id: ID,
    pub attempt_id: ID,
    pub status: AttemptStatus,
    pub answered_questions: i32,
    pub total_questions: i32,
    pub percentage: f64,
    pub passed: bool,
    pub attempt_count: i32,
}

impl From<QuizProgressRecord> for QuizProgress {
    fn from(value: QuizProgressRecord) -> Self {
        Self {
            quiz_id: value.quiz_id.into(),
            attempt_id: value.attempt_id.into(),
            status: if value.status == STATUS_SUBMITTED { AttemptStatus::Submitted } else { AttemptStatus::InProgress },
            answered_questions: value.answered_questions,
            total_questions: value.total_questions,
            percentage: value.percentage,
            passed: value.passed,
            attempt_count: value.attempt_count as i32,
        }
    }
}

#[derive(SimpleObject)]
#[graphql(complex)]
pub struct QuizAttempt {
    pub id: ID,
    pub quiz_id: ID,
    pub status: AttemptStatus,
    pub started_at: DateTime<Utc>,
    pub submitted_at: Option<DateTime<Utc>>,
    pub total_questions: i32,
    pub answered_questions: i32,
    /// Final values are set at submission (0 while in progress).
    pub correct_answers: i32,
    pub score: i32,
    pub percentage: f64,
    pub earned_xp: i32,
    pub time_spent_seconds: i32,
    #[graphql(skip)]
    quiz_uuid: Uuid,
    #[graphql(skip)]
    record: AttemptRecord,
}

impl From<AttemptRecord> for QuizAttempt {
    fn from(a: AttemptRecord) -> Self {
        Self {
            id: a.id.into(),
            quiz_id: a.quiz_id.into(),
            status: if a.status == STATUS_SUBMITTED { AttemptStatus::Submitted } else { AttemptStatus::InProgress },
            started_at: a.started_at,
            submitted_at: a.submitted_at,
            total_questions: a.total_questions,
            answered_questions: a.answered_questions,
            correct_answers: a.correct_answers,
            score: a.score,
            percentage: a.percentage,
            earned_xp: a.earned_xp,
            time_spent_seconds: a.time_spent_seconds,
            quiz_uuid: a.quiz_id,
            record: a,
        }
    }
}

#[ComplexObject]
impl QuizAttempt {
    /// When the time limit runs out; null when the quiz is untimed.
    async fn expires_at(&self, ctx: &Context<'_>) -> Result<Option<DateTime<Utc>>, ApiError> {
        let quiz = services(ctx).quizzes.get_any(self.quiz_uuid).await?;
        Ok(quiz.time_limit_seconds.map(|s| self.started_at + Duration::seconds(i64::from(s))))
    }

    /// Quiz questions (no answer key).
    async fn questions(&self, ctx: &Context<'_>) -> Result<Vec<LearnerQuestion>, ApiError> {
        let user = require_auth(ctx)?;
        // Ownership is re-checked here so this field is safe wherever the attempt appears.
        services(ctx).quizzes.get_attempt(user.id, self.record.id).await?;
        Ok(services(ctx).quizzes.questions_with_options(self.quiz_uuid).await?.into_iter().map(Into::into).collect())
    }

    /// Answers already given (final), so a client can resume mid-quiz.
    async fn answers(&self, ctx: &Context<'_>) -> Result<Vec<AnswerResult>, ApiError> {
        let user = require_auth(ctx)?;
        services(ctx).quizzes.get_attempt(user.id, self.record.id).await?;
        Ok(services(ctx).quizzes.answers_for_attempt(&self.record).await?.into_iter().map(Into::into).collect())
    }
}

/// Immediate feedback for one answered question.
#[derive(SimpleObject)]
pub struct AnswerResult {
    pub question_id: ID,
    pub selected_option_id: Option<ID>,
    pub is_correct: bool,
    pub correct_option_id: ID,
    pub explanation: Option<String>,
    pub points_awarded: i32,
    pub answered_questions: i32,
    pub total_questions: i32,
}

impl From<AnswerOutcome> for AnswerResult {
    fn from(a: AnswerOutcome) -> Self {
        Self {
            question_id: a.question_id.into(),
            selected_option_id: a.selected_option_id.map(Into::into),
            is_correct: a.is_correct,
            correct_option_id: a.correct_option_id.into(),
            explanation: a.explanation,
            points_awarded: a.points_awarded,
            answered_questions: a.answered_questions,
            total_questions: a.total_questions,
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "LevelProgress")]
pub struct LevelProgressView {
    pub level: i32,
    pub total_xp: i64,
    pub current_level_xp: i64,
    pub next_level_xp: i64,
    pub xp_into_level: i64,
    pub xp_to_next_level: i64,
    pub progress_percent: f64,
}

impl From<LevelProgress> for LevelProgressView {
    fn from(p: LevelProgress) -> Self {
        Self {
            level: p.level,
            total_xp: p.total_xp,
            current_level_xp: p.current_level_xp,
            next_level_xp: p.next_level_xp,
            xp_into_level: p.xp_into_level,
            xp_to_next_level: p.xp_to_next_level,
            progress_percent: p.progress_percent,
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "XpBreakdown")]
pub struct XpBreakdownView {
    pub correct_answers_xp: i32,
    pub completion_bonus: i32,
    pub perfect_bonus: i32,
    pub total: i32,
}

impl From<DomainXp> for XpBreakdownView {
    fn from(x: DomainXp) -> Self {
        Self {
            correct_answers_xp: x.correct_answers_xp,
            completion_bonus: x.completion_bonus,
            perfect_bonus: x.perfect_bonus,
            total: x.total,
        }
    }
}

#[derive(SimpleObject)]
pub struct Streak {
    pub current: i32,
    pub longest: i32,
    pub active_today: bool,
    pub last_activity_date: Option<NaiveDate>,
}

impl From<dash::StreakView> for Streak {
    fn from(s: dash::StreakView) -> Self {
        Self {
            current: s.current,
            longest: s.longest,
            active_today: s.active_today,
            last_activity_date: s.last_activity_date,
        }
    }
}

#[derive(SimpleObject)]
pub struct MasteryChange {
    pub concept_id: ID,
    pub concept_name: String,
    /// Null the first time the learner is assessed on this concept.
    pub before: Option<f64>,
    pub after: f64,
}

impl From<DomainMasteryChange> for MasteryChange {
    fn from(m: DomainMasteryChange) -> Self {
        Self { concept_id: m.concept_id.into(), concept_name: m.concept_name, before: m.before, after: m.after }
    }
}

#[derive(SimpleObject)]
pub struct ReviewOption {
    pub id: ID,
    pub option_text: String,
    pub option_order: i32,
    pub is_correct: bool,
}

impl From<OptionRecord> for ReviewOption {
    fn from(o: OptionRecord) -> Self {
        Self { id: o.id.into(), option_text: o.option_text, option_order: o.option_order, is_correct: o.is_correct }
    }
}

/// Per-question review. Only available after submission, so exposing the answer key is safe.
#[derive(SimpleObject)]
pub struct QuestionReview {
    pub question_id: ID,
    pub order: i32,
    pub question_text: String,
    pub explanation: Option<String>,
    pub points: i32,
    pub points_awarded: i32,
    pub is_correct: bool,
    pub selected_option_id: Option<ID>,
    pub correct_option_id: Option<ID>,
    pub options: Vec<ReviewOption>,
}

impl From<ReviewItem> for QuestionReview {
    fn from(r: ReviewItem) -> Self {
        let correct = r.options.iter().find(|o| o.is_correct).map(|o| ID::from(o.id));
        let q: QuizQuestionRecord = r.question;
        Self {
            question_id: q.question_id.into(),
            order: q.question_order,
            question_text: q.question_text,
            explanation: q.explanation,
            points: q.points,
            points_awarded: r.points_awarded,
            is_correct: r.is_correct,
            selected_option_id: r.selected_option_id.map(ID::from),
            correct_option_id: correct,
            options: r.options.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(SimpleObject)]
pub struct QuizResult {
    pub attempt: QuizAttempt,
    pub quiz: Quiz,
    pub passed: bool,
    pub correct_answers: i32,
    pub total_questions: i32,
    pub score: i32,
    pub percentage: f64,
    pub xp: XpBreakdownView,
    pub level: LevelProgressView,
    pub previous_level: i32,
    pub leveled_up: bool,
    pub streak: Streak,
    pub mastery_changes: Vec<MasteryChange>,
    pub review: Vec<QuestionReview>,
}

impl From<QuizOutcome> for QuizResult {
    fn from(o: QuizOutcome) -> Self {
        let submitted_day = o.attempt.submitted_at.map(|t| t.date_naive());
        Self {
            passed: o.passed,
            correct_answers: o.attempt.correct_answers,
            total_questions: o.attempt.total_questions,
            score: o.attempt.score,
            percentage: o.attempt.percentage,
            xp: o.summary.xp.into(),
            level: o.summary.level_progress().into(),
            previous_level: o.summary.level_before,
            leveled_up: o.summary.level_after > o.summary.level_before,
            streak: Streak {
                current: o.summary.streak_current,
                longest: o.summary.streak_longest,
                active_today: true,
                last_activity_date: submitted_day,
            },
            mastery_changes: o.summary.mastery_changes.into_iter().map(Into::into).collect(),
            review: o.review.into_iter().map(Into::into).collect(),
            quiz: o.quiz.into(),
            attempt: o.attempt.into(),
        }
    }
}

// =============================================================================
// Dashboard & mastery
// =============================================================================

#[derive(SimpleObject)]
pub struct TodayStats {
    pub questions_answered: i32,
    pub correct_answers: i32,
    pub accuracy_percent: f64,
    pub quizzes_started: i32,
    pub quizzes_remaining: i32,
}

#[derive(SimpleObject)]
pub struct SubjectProgress {
    pub subject_id: ID,
    pub subject_name: String,
    /// Average mastery across practised concepts, 0-100.
    pub mastery_percent: f64,
    pub concepts_practiced: i32,
}

#[derive(SimpleObject)]
pub struct ContinueLearning {
    pub quiz: Quiz,
    /// Set when there is an unfinished attempt to resume.
    pub attempt_id: Option<ID>,
    pub answered_questions: Option<i32>,
}

#[derive(SimpleObject)]
pub struct WeeklyGoal {
    pub completed: i32,
    pub target: i32,
}

#[derive(SimpleObject)]
pub struct Dashboard {
    pub user: User,
    pub level: LevelProgressView,
    pub streak: Streak,
    pub weekly_goal: WeeklyGoal,
    pub today: TodayStats,
    pub subjects: Vec<SubjectProgress>,
    pub continue_learning: Option<ContinueLearning>,
}

impl From<dash::Dashboard> for Dashboard {
    fn from(d: dash::Dashboard) -> Self {
        Self {
            user: User::new(d.user, d.roles),
            level: d.level.into(),
            streak: d.streak.into(),
            weekly_goal: WeeklyGoal { completed: d.weekly_goal.completed, target: d.weekly_goal.target },
            today: TodayStats {
                questions_answered: d.today.questions_answered as i32,
                correct_answers: d.today.correct_answers as i32,
                accuracy_percent: d.today.accuracy_percent,
                quizzes_started: d.today.quizzes_started,
                quizzes_remaining: d.today.quizzes_remaining,
            },
            subjects: d
                .subjects
                .into_iter()
                .map(|s| SubjectProgress {
                    subject_id: s.subject_id.into(),
                    subject_name: s.subject_name,
                    mastery_percent: s.mastery_percent,
                    concepts_practiced: s.concepts_practiced as i32,
                })
                .collect(),
            continue_learning: d.continue_learning.map(|c| ContinueLearning {
                answered_questions: c.attempt.as_ref().map(|a| a.answered_questions),
                attempt_id: c.attempt.map(|a| a.id.into()),
                quiz: c.quiz.into(),
            }),
        }
    }
}

#[derive(SimpleObject)]
pub struct Mastery {
    pub concept_id: ID,
    pub concept_name: String,
    pub topic_id: ID,
    pub topic_name: String,
    pub subject_id: ID,
    pub subject_name: String,
    pub mastery_score: f64,
    pub attempts: i32,
    pub correct_attempts: i32,
    pub incorrect_attempts: i32,
    pub last_score: Option<f64>,
    pub best_score: Option<f64>,
    pub last_attempted_at: Option<DateTime<Utc>>,
}

impl From<MasteryDetail> for Mastery {
    fn from(m: MasteryDetail) -> Self {
        Self {
            concept_id: m.concept_id.into(),
            concept_name: m.concept_name,
            topic_id: m.topic_id.into(),
            topic_name: m.topic_name,
            subject_id: m.subject_id.into(),
            subject_name: m.subject_name,
            mastery_score: m.mastery_score,
            attempts: m.attempts,
            correct_attempts: m.correct_attempts,
            incorrect_attempts: m.incorrect_attempts,
            last_score: m.last_score,
            best_score: m.best_score,
            last_attempted_at: m.last_attempted_at,
        }
    }
}

// =============================================================================
// Admin (includes the answer key; only reachable via admin-guarded resolvers)
// =============================================================================

#[derive(SimpleObject)]
pub struct AdminOption {
    pub id: ID,
    pub option_text: String,
    pub option_order: i32,
    pub is_correct: bool,
}

#[derive(SimpleObject)]
pub struct AdminQuestion {
    pub id: ID,
    pub concept_id: ID,
    pub question_text: String,
    pub question_type: String,
    pub difficulty: Difficulty,
    pub explanation: Option<String>,
    pub points: i32,
    pub estimated_time_seconds: Option<i32>,
    pub is_published: bool,
    pub created_at: DateTime<Utc>,
    pub options: Vec<AdminOption>,
}

#[derive(SimpleObject)]
pub struct AdminQuestionPage {
    pub items: Vec<AdminQuestion>,
    pub total_count: i64,
    pub limit: i32,
    pub offset: i32,
}

impl From<(QuestionRecord, Vec<OptionRecord>)> for AdminQuestion {
    fn from((q, opts): (QuestionRecord, Vec<OptionRecord>)) -> Self {
        Self {
            id: q.id.into(),
            concept_id: q.concept_id.into(),
            question_text: q.question_text,
            question_type: q.question_type,
            difficulty: diff(&q.difficulty),
            explanation: q.explanation,
            points: q.points,
            estimated_time_seconds: q.estimated_time_seconds,
            is_published: q.is_published,
            created_at: q.created_at,
            options: opts
                .into_iter()
                .map(|o| AdminOption {
                    id: o.id.into(),
                    option_text: o.option_text,
                    option_order: o.option_order,
                    is_correct: o.is_correct,
                })
                .collect(),
        }
    }
}

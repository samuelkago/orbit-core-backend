use crate::{admin::model::*, error::AppResult};
use sqlx::PgPool;
use uuid::Uuid;

const STUDENT_SELECT: &str = "SELECT u.id,u.email,u.username,u.display_name,u.status,
 CASE WHEN u.account_tier<>'free' AND u.premium_expires_at>NOW() THEN u.account_tier ELSE 'free' END account_tier,
 u.premium_expires_at,u.total_xp,u.current_level,lp.grade_id,g.name grade_name,COALESCE(lp.onboarding_completed,FALSE) onboarding_completed,
 COUNT(DISTINCT qa.id) attempt_count,COUNT(DISTINCT qa.id) FILTER(WHERE qa.status='submitted') completed_attempts,
 COALESCE(AVG(qa.percentage) FILTER(WHERE qa.status='submitted'),0)::float8 average_score,
 COALESCE((SELECT SUM(p.amount) FROM payments p WHERE p.user_id=u.id AND p.status='success'),0)::bigint total_paid,
 MAX(COALESCE(qa.submitted_at,qa.started_at)) last_activity_at,u.last_login_at,u.created_at
 FROM users u JOIN user_roles ur ON ur.user_id=u.id JOIN roles role ON role.id=ur.role_id AND role.name='learner'
 LEFT JOIN learner_profiles lp ON lp.user_id=u.id LEFT JOIN grades g ON g.id=lp.grade_id LEFT JOIN quiz_attempts qa ON qa.user_id=u.id";

pub async fn students(
    pool: &PgPool,
    search: Option<&str>,
    status: Option<&str>,
    tier: Option<&str>,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<StudentSummary>> {
    Ok(sqlx::query_as::<_, StudentSummary>(&format!("{STUDENT_SELECT} WHERE ($1::text IS NULL OR u.email ILIKE '%'||$1||'%' OR u.username ILIKE '%'||$1||'%' OR u.display_name ILIKE '%'||$1||'%') AND ($2::text IS NULL OR u.status=$2) AND ($3::text IS NULL OR (CASE WHEN u.account_tier<>'free' AND u.premium_expires_at>NOW() THEN u.account_tier ELSE 'free' END)=$3) GROUP BY u.id,lp.grade_id,g.name,lp.onboarding_completed ORDER BY u.created_at DESC LIMIT $4 OFFSET $5"))
        .bind(search).bind(status).bind(tier).bind(limit).bind(offset).fetch_all(pool).await?)
}
pub async fn students_count(
    pool: &PgPool,
    search: Option<&str>,
    status: Option<&str>,
    tier: Option<&str>,
) -> AppResult<i64> {
    Ok(sqlx::query_scalar("SELECT COUNT(DISTINCT u.id) FROM users u JOIN user_roles ur ON ur.user_id=u.id JOIN roles r ON r.id=ur.role_id AND r.name='learner' WHERE ($1::text IS NULL OR u.email ILIKE '%'||$1||'%' OR u.username ILIKE '%'||$1||'%' OR u.display_name ILIKE '%'||$1||'%') AND ($2::text IS NULL OR u.status=$2) AND ($3::text IS NULL OR (CASE WHEN u.account_tier<>'free' AND u.premium_expires_at>NOW() THEN u.account_tier ELSE 'free' END)=$3)")
        .bind(search).bind(status).bind(tier).fetch_one(pool).await?)
}
pub async fn student(pool: &PgPool, id: Uuid) -> AppResult<Option<StudentSummary>> {
    Ok(sqlx::query_as::<_, StudentSummary>(&format!(
        "{STUDENT_SELECT} WHERE u.id=$1 GROUP BY u.id,lp.grade_id,g.name,lp.onboarding_completed"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?)
}
pub async fn student_subjects(pool: &PgPool, id: Uuid) -> AppResult<Vec<StudentSubject>> {
    Ok(sqlx::query_as("SELECT s.id,s.name,s.code FROM learner_subjects ls JOIN subjects s ON s.id=ls.subject_id WHERE ls.user_id=$1 ORDER BY s.name").bind(id).fetch_all(pool).await?)
}
pub async fn student_attempts(pool: &PgPool, id: Uuid) -> AppResult<Vec<StudentAttempt>> {
    Ok(sqlx::query_as("SELECT a.id,a.quiz_id,q.title quiz_title,a.status,a.percentage::float8 percentage,a.correct_answers,a.total_questions,a.earned_xp,a.time_spent_seconds,a.started_at,a.submitted_at FROM quiz_attempts a JOIN quizzes q ON q.id=a.quiz_id WHERE a.user_id=$1 ORDER BY a.started_at DESC LIMIT 100").bind(id).fetch_all(pool).await?)
}
pub async fn student_mastery(pool: &PgPool, id: Uuid) -> AppResult<Vec<StudentMastery>> {
    Ok(sqlx::query_as("SELECT lm.concept_id,c.name concept_name,s.name subject_name,lm.mastery_score::float8 mastery_score,lm.attempts,lm.correct_attempts,lm.last_attempted_at FROM learner_mastery lm JOIN concepts c ON c.id=lm.concept_id JOIN topics t ON t.id=c.topic_id JOIN subjects s ON s.id=t.subject_id WHERE lm.user_id=$1 ORDER BY lm.mastery_score DESC").bind(id).fetch_all(pool).await?)
}

pub async fn payments(
    pool: &PgPool,
    user_id: Option<Uuid>,
    search: Option<&str>,
    status: Option<&str>,
    product: Option<&str>,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<AdminPayment>> {
    Ok(sqlx::query_as("SELECT p.id,p.user_id,COALESCE(u.email,p.buyer_email) user_email,u.display_name user_name,p.reference,p.amount,p.currency,p.status,p.product_type,p.resource_id,r.source_title resource_title,p.paid_at,p.subscription_ends_at,p.created_at FROM payments p LEFT JOIN users u ON u.id=p.user_id LEFT JOIN learning_resources r ON r.id=p.resource_id WHERE ($1::uuid IS NULL OR p.user_id=$1) AND ($2::text IS NULL OR p.reference ILIKE '%'||$2||'%' OR COALESCE(u.email,p.buyer_email) ILIKE '%'||$2||'%') AND ($3::text IS NULL OR p.status=$3) AND ($4::text IS NULL OR p.product_type=$4) ORDER BY p.created_at DESC LIMIT $5 OFFSET $6").bind(user_id).bind(search).bind(status).bind(product).bind(limit).bind(offset).fetch_all(pool).await?)
}
pub async fn payments_count(
    pool: &PgPool,
    user_id: Option<Uuid>,
    search: Option<&str>,
    status: Option<&str>,
    product: Option<&str>,
) -> AppResult<i64> {
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM payments p LEFT JOIN users u ON u.id=p.user_id WHERE ($1::uuid IS NULL OR p.user_id=$1) AND ($2::text IS NULL OR p.reference ILIKE '%'||$2||'%' OR COALESCE(u.email,p.buyer_email) ILIKE '%'||$2||'%') AND ($3::text IS NULL OR p.status=$3) AND ($4::text IS NULL OR p.product_type=$4)").bind(user_id).bind(search).bind(status).bind(product).fetch_one(pool).await?)
}

pub async fn metrics(pool: &PgPool) -> AppResult<AdminMetrics> {
    Ok(sqlx::query_as("SELECT
 (SELECT COUNT(DISTINCT u.id) FROM users u JOIN user_roles ur ON ur.user_id=u.id JOIN roles r ON r.id=ur.role_id WHERE r.name='learner') total_students,
 (SELECT COUNT(*) FROM users WHERE created_at>=NOW()-INTERVAL '7 days') new_students_7d,(SELECT COUNT(*) FROM users WHERE created_at>=NOW()-INTERVAL '30 days') new_students_30d,
 (SELECT COUNT(DISTINCT user_id) FROM quiz_attempts WHERE started_at>=NOW()-INTERVAL '7 days') active_students_7d,(SELECT COUNT(DISTINCT user_id) FROM quiz_attempts WHERE started_at>=NOW()-INTERVAL '30 days') active_students_30d,
 (SELECT COUNT(*) FROM users WHERE account_tier<>'free' AND premium_expires_at>NOW()) premium_students,(SELECT COUNT(*) FROM learner_profiles WHERE onboarding_completed) onboarding_completed,
 (SELECT COUNT(*) FROM quiz_attempts) total_attempts,(SELECT COUNT(*) FROM quiz_attempts WHERE status='submitted') completed_attempts,COALESCE((SELECT AVG(percentage)::float8 FROM quiz_attempts WHERE status='submitted'),0) average_score,
 (SELECT COUNT(*) FROM quiz_answers) questions_answered,(SELECT COUNT(*) FROM quiz_answers WHERE is_correct) correct_answers,
 (SELECT COUNT(*) FROM payments WHERE status='success') successful_payments,(SELECT COUNT(*) FROM payments WHERE status IN ('initialized','pending')) pending_payments,COALESCE((SELECT SUM(amount) FROM payments WHERE status='success'),0)::bigint total_revenue,
 COALESCE((SELECT SUM(amount) FROM payments WHERE status='success' AND product_type IN ('quiz_subscription','quiz_resources_subscription','premium_subscription')),0)::bigint subscription_revenue,COALESCE((SELECT SUM(amount) FROM payments WHERE status='success' AND product_type='learning_resource'),0)::bigint resource_revenue,
 (SELECT COUNT(*) FROM grades) grades,(SELECT COUNT(*) FROM subjects) subjects,(SELECT COUNT(*) FROM questions) questions,(SELECT COUNT(*) FROM quizzes) quizzes,(SELECT COUNT(*) FROM learning_resources) resources").fetch_one(pool).await?)
}
pub async fn daily_metrics(pool: &PgPool) -> AppResult<Vec<DailyMetric>> {
    Ok(sqlx::query_as("WITH days AS (SELECT generate_series((CURRENT_DATE-29)::timestamp,CURRENT_DATE::timestamp,'1 day')::date date) SELECT d.date,COALESCE((SELECT COUNT(*) FROM users u WHERE u.created_at>=d.date AND u.created_at<d.date+1),0) signups,COALESCE((SELECT COUNT(DISTINCT a.user_id) FROM quiz_attempts a WHERE a.started_at>=d.date AND a.started_at<d.date+1),0) active_students,COALESCE((SELECT COUNT(*) FROM quiz_attempts a WHERE a.started_at>=d.date AND a.started_at<d.date+1),0) attempts,COALESCE((SELECT SUM(p.amount) FROM payments p WHERE p.status='success' AND p.paid_at>=d.date AND p.paid_at<d.date+1),0)::bigint revenue FROM days d ORDER BY d.date").fetch_all(pool).await?)
}

/// Of `candidates`, the subjects that are active in `grade_id`.
pub async fn subjects_offered_in_grade<'e>(
    ex: impl sqlx::PgExecutor<'e>,
    grade_id: Uuid,
    candidates: &[Uuid],
) -> AppResult<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT subject_id FROM grade_subjects WHERE grade_id = $1 AND subject_id = ANY($2) AND is_active = TRUE",
    )
    .bind(grade_id)
    .bind(candidates)
    .fetch_all(ex)
    .await?)
}

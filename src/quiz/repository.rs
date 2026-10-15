use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{types::Json, PgExecutor};
use uuid::Uuid;

use super::model::*;
use crate::error::AppResult;

const QUIZ_COLS: &str = "q.id, q.title, q.description, q.grade_id, q.subject_id, q.topic_id, q.difficulty,
    q.is_free, q.time_limit_seconds, q.pass_percentage, q.is_published, q.archived_at, q.created_by, q.created_at,
    q.updated_at,
    (SELECT COUNT(*) FROM quiz_questions qq WHERE qq.quiz_id = q.id) AS question_count";

const ATTEMPT_COLS: &str = "id, quiz_id, user_id, status, started_at, submitted_at, total_questions,
    answered_questions, correct_answers, score, percentage::float8 AS percentage, earned_xp,
    time_spent_seconds, result_summary";

// ---- quizzes --------------------------------------------------------------------

pub async fn get_quiz<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<QuizRecord>> {
    Ok(sqlx::query_as::<_, QuizRecord>(&format!("SELECT {QUIZ_COLS} FROM quizzes q WHERE q.id = $1"))
        .bind(id)
        .fetch_optional(ex)
        .await?)
}

pub async fn list_quizzes<'e>(
    ex: impl PgExecutor<'e>,
    f: &QuizFilter,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<QuizRecord>> {
    Ok(sqlx::query_as::<_, QuizRecord>(&format!(
        "SELECT {QUIZ_COLS} FROM quizzes q
         WHERE ($1::uuid IS NULL OR q.grade_id   = $1)
           AND ($2::uuid IS NULL OR q.subject_id = $2)
           AND ($3::uuid IS NULL OR q.topic_id   = $3)
           AND ($4::bool IS NULL OR q.is_published = $4)
           AND ($5::uuid[] IS NULL OR q.subject_id = ANY($5))
           AND q.archived_at IS NULL
         ORDER BY q.created_at, q.id
         LIMIT $6 OFFSET $7"
    ))
    .bind(f.grade_id)
    .bind(f.subject_id)
    .bind(f.topic_id)
    .bind(f.is_published)
    .bind(&f.subject_ids)
    .bind(limit)
    .bind(offset)
    .fetch_all(ex)
    .await?)
}

pub async fn count_quizzes<'e>(ex: impl PgExecutor<'e>, f: &QuizFilter) -> AppResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COUNT(*) FROM quizzes q
         WHERE ($1::uuid IS NULL OR q.grade_id = $1)
           AND ($2::uuid IS NULL OR q.subject_id = $2)
           AND ($3::uuid IS NULL OR q.topic_id = $3)
           AND ($4::bool IS NULL OR q.is_published = $4)
           AND ($5::uuid[] IS NULL OR q.subject_id = ANY($5))
           AND q.archived_at IS NULL",
    )
    .bind(f.grade_id)
    .bind(f.subject_id)
    .bind(f.topic_id)
    .bind(f.is_published)
    .bind(&f.subject_ids)
    .fetch_one(ex)
    .await?)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_quiz<'e>(
    ex: impl PgExecutor<'e>,
    title: &str,
    description: Option<&str>,
    grade_id: Uuid,
    subject_id: Uuid,
    topic_id: Option<Uuid>,
    difficulty: &str,
    is_free: bool,
    time_limit_seconds: Option<i32>,
    pass_percentage: i32,
    created_by: Uuid,
) -> AppResult<Uuid> {
    Ok(sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO quizzes
            (title, description, grade_id, subject_id, topic_id, difficulty, is_free,
             time_limit_seconds, pass_percentage, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING id",
    )
    .bind(title)
    .bind(description)
    .bind(grade_id)
    .bind(subject_id)
    .bind(topic_id)
    .bind(difficulty)
    .bind(is_free)
    .bind(time_limit_seconds)
    .bind(pass_percentage)
    .bind(created_by)
    .fetch_one(ex)
    .await?)
}

/// Attach questions in the given order, taking each question's own point value.
/// Returns how many rows were inserted (fewer than requested => unknown question ids).
pub async fn insert_quiz_questions<'e>(
    ex: impl PgExecutor<'e>,
    quiz_id: Uuid,
    question_ids: &[Uuid],
) -> AppResult<u64> {
    let res = sqlx::query(
        "INSERT INTO quiz_questions (quiz_id, question_id, question_order, points)
         SELECT $1, q.id, u.ord::int, q.points
         FROM unnest($2::uuid[]) WITH ORDINALITY AS u(qid, ord)
         JOIN questions q ON q.id = u.qid",
    )
    .bind(quiz_id)
    .bind(question_ids)
    .execute(ex)
    .await?;
    Ok(res.rows_affected())
}

/// `(total questions, unpublished questions)` for a quiz.
pub async fn question_publish_state<'e>(ex: impl PgExecutor<'e>, quiz_id: Uuid) -> AppResult<(i64, i64)> {
    Ok(sqlx::query_as::<_, (i64, i64)>(
        "SELECT COUNT(*), COUNT(*) FILTER (WHERE NOT q.is_published)
         FROM quiz_questions qq JOIN questions q ON q.id = qq.question_id
         WHERE qq.quiz_id = $1",
    )
    .bind(quiz_id)
    .fetch_one(ex)
    .await?)
}

pub async fn set_quiz_published<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<u64> {
    Ok(sqlx::query("UPDATE quizzes SET is_published = TRUE WHERE id = $1").bind(id).execute(ex).await?.rows_affected())
}

pub async fn list_quiz_questions<'e>(ex: impl PgExecutor<'e>, quiz_id: Uuid) -> AppResult<Vec<QuizQuestionRecord>> {
    Ok(sqlx::query_as::<_, QuizQuestionRecord>(
        "SELECT qq.question_id, qq.question_order, qq.points,
                q.concept_id, c.name AS concept_name,
                q.question_text, q.question_type, q.difficulty, q.explanation, q.estimated_time_seconds
         FROM quiz_questions qq
         JOIN questions q ON q.id = qq.question_id
         JOIN concepts  c ON c.id = q.concept_id
         WHERE qq.quiz_id = $1
         ORDER BY qq.question_order",
    )
    .bind(quiz_id)
    .fetch_all(ex)
    .await?)
}

/// Common table expressions deciding which quizzes a learner may see.
/// Binds: $1 user_id, $2 initial allowance, $3 allowance per completed quiz.
const UNLOCK_CTES: &str = "
    ranked AS (
        SELECT q.id, q.grade_id, q.subject_id,
               ROW_NUMBER() OVER (
                   PARTITION BY q.grade_id, q.subject_id
                   ORDER BY CASE q.difficulty WHEN 'easy' THEN 0 WHEN 'medium' THEN 1 ELSE 2 END, q.created_at, q.id
               ) AS rn,
               EXISTS (SELECT 1 FROM quiz_attempts a WHERE a.user_id = $1 AND a.quiz_id = q.id) AS started
        FROM quizzes q
        WHERE q.is_published AND q.archived_at IS NULL
    ),
    done AS (
        SELECT q.grade_id, q.subject_id, COUNT(DISTINCT a.quiz_id) AS n
        FROM quiz_attempts a JOIN quizzes q ON q.id = a.quiz_id
        WHERE a.user_id = $1 AND a.status = 'submitted'
        GROUP BY q.grade_id, q.subject_id
    ),
    unlocked AS (
        SELECT r.id FROM ranked r
        LEFT JOIN done d ON d.grade_id = r.grade_id AND d.subject_id = r.subject_id
        WHERE r.started OR r.rn <= $2 + $3 * COALESCE(d.n, 0)
    )";

/// Published quizzes the learner may see, honouring the progressive unlock rules.
pub async fn list_unlocked_quizzes<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    policy: UnlockPolicy,
    f: &QuizFilter,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<QuizRecord>> {
    Ok(sqlx::query_as::<_, QuizRecord>(&format!(
        "WITH {UNLOCK_CTES}
         SELECT {QUIZ_COLS} FROM quizzes q
         WHERE q.id IN (SELECT id FROM unlocked)
           AND ($4::uuid IS NULL OR q.grade_id   = $4)
           AND ($5::uuid IS NULL OR q.subject_id = $5)
           AND ($6::uuid IS NULL OR q.topic_id   = $6)
           AND ($7::uuid[] IS NULL OR q.subject_id = ANY($7))
         ORDER BY q.created_at, q.id
         LIMIT $8 OFFSET $9"
    ))
    .bind(user_id)
    .bind(policy.initial)
    .bind(policy.per_completion)
    .bind(f.grade_id)
    .bind(f.subject_id)
    .bind(f.topic_id)
    .bind(&f.subject_ids)
    .bind(limit)
    .bind(offset)
    .fetch_all(ex)
    .await?)
}

pub async fn is_quiz_unlocked<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    policy: UnlockPolicy,
    quiz_id: Uuid,
) -> AppResult<bool> {
    Ok(sqlx::query_scalar(&format!(
        "WITH {UNLOCK_CTES} SELECT EXISTS (SELECT 1 FROM unlocked WHERE id = $4)"
    ))
    .bind(user_id)
    .bind(policy.initial)
    .bind(policy.per_completion)
    .bind(quiz_id)
    .fetch_one(ex)
    .await?)
}

/// Unlocked / total / completed counts per subject, for the learner's grade.
pub async fn unlock_summary<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    policy: UnlockPolicy,
    grade_id: Uuid,
    subject_ids: &[Uuid],
) -> AppResult<Vec<SubjectUnlockRecord>> {
    Ok(sqlx::query_as::<_, SubjectUnlockRecord>(&format!(
        "WITH {UNLOCK_CTES}
         SELECT r.subject_id,
                COUNT(*) AS total,
                COUNT(*) FILTER (WHERE r.id IN (SELECT id FROM unlocked)) AS unlocked,
                COALESCE(MAX(d.n), 0) AS completed
         FROM ranked r
         LEFT JOIN done d ON d.grade_id = r.grade_id AND d.subject_id = r.subject_id
         WHERE r.grade_id = $4 AND r.subject_id = ANY($5)
         GROUP BY r.subject_id
         ORDER BY r.subject_id"
    ))
    .bind(user_id)
    .bind(policy.initial)
    .bind(policy.per_completion)
    .bind(grade_id)
    .bind(subject_ids)
    .fetch_all(ex)
    .await?)
}

/// The next free quiz the learner has not completed, restricted to what is unlocked
/// and ordered easy -> hard.
pub async fn next_unattempted_quiz<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    policy: UnlockPolicy,
    grade_id: Uuid,
    subject_ids: &[Uuid],
) -> AppResult<Option<QuizRecord>> {
    Ok(sqlx::query_as::<_, QuizRecord>(&format!(
        "WITH {UNLOCK_CTES}
         SELECT {QUIZ_COLS} FROM quizzes q
         WHERE q.id IN (SELECT id FROM unlocked) AND q.is_free
           AND q.grade_id = $4 AND q.subject_id = ANY($5)
           AND NOT EXISTS (SELECT 1 FROM quiz_attempts a
                           WHERE a.user_id = $1 AND a.quiz_id = q.id AND a.status = 'submitted')
         ORDER BY CASE q.difficulty WHEN 'easy' THEN 0 WHEN 'medium' THEN 1 ELSE 2 END, q.created_at, q.id
         LIMIT 1"
    ))
    .bind(user_id)
    .bind(policy.initial)
    .bind(policy.per_completion)
    .bind(grade_id)
    .bind(subject_ids)
    .fetch_optional(ex)
    .await?)
}

/// Fallback when everything unlocked is complete: the first unlocked free quiz.
pub async fn first_published_quiz<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    policy: UnlockPolicy,
    grade_id: Uuid,
    subject_ids: &[Uuid],
) -> AppResult<Option<QuizRecord>> {
    Ok(sqlx::query_as::<_, QuizRecord>(&format!(
        "WITH {UNLOCK_CTES}
         SELECT {QUIZ_COLS} FROM quizzes q
         WHERE q.id IN (SELECT id FROM unlocked) AND q.is_free
           AND q.grade_id = $4 AND q.subject_id = ANY($5)
         ORDER BY q.created_at, q.id LIMIT 1"
    ))
    .bind(user_id)
    .bind(policy.initial)
    .bind(policy.per_completion)
    .bind(grade_id)
    .bind(subject_ids)
    .fetch_optional(ex)
    .await?)
}

// ---- attempts -------------------------------------------------------------------

pub async fn find_in_progress<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    quiz_id: Uuid,
) -> AppResult<Option<AttemptRecord>> {
    Ok(sqlx::query_as::<_, AttemptRecord>(&format!(
        "SELECT {ATTEMPT_COLS} FROM quiz_attempts
         WHERE user_id = $1 AND quiz_id = $2 AND status = 'in_progress' FOR UPDATE"
    ))
    .bind(user_id)
    .bind(quiz_id)
    .fetch_optional(ex)
    .await?)
}

pub async fn latest_in_progress<'e>(ex: impl PgExecutor<'e>, user_id: Uuid) -> AppResult<Option<AttemptRecord>> {
    Ok(sqlx::query_as::<_, AttemptRecord>(&format!(
        "SELECT {ATTEMPT_COLS} FROM quiz_attempts
         WHERE user_id = $1 AND status = 'in_progress'
         ORDER BY started_at DESC LIMIT 1"
    ))
    .bind(user_id)
    .fetch_optional(ex)
    .await?)
}

pub async fn latest_progress_by_quiz<'e>(ex: impl PgExecutor<'e>, user_id: Uuid) -> AppResult<Vec<QuizProgressRecord>> {
    Ok(sqlx::query_as::<_, QuizProgressRecord>(
        "SELECT DISTINCT ON (a.quiz_id)
                a.quiz_id, a.id AS attempt_id, a.status, a.answered_questions,
                a.total_questions, a.percentage::float8 AS percentage,
                (a.status = 'submitted' AND a.percentage >= q.pass_percentage) AS passed,
                COUNT(*) OVER (PARTITION BY a.quiz_id) AS attempt_count
         FROM quiz_attempts a
         JOIN quizzes q ON q.id = a.quiz_id
         WHERE a.user_id = $1
         ORDER BY a.quiz_id, a.started_at DESC, a.id DESC",
    )
    .bind(user_id)
    .fetch_all(ex)
    .await?)
}

/// Race-safe insert: relies on the partial unique index `uq_quiz_attempts_one_active`.
/// Returns `None` if the learner already has an in-progress attempt for this quiz.
pub async fn insert_attempt<'e>(
    ex: impl PgExecutor<'e>,
    quiz_id: Uuid,
    user_id: Uuid,
    total_questions: i32,
) -> AppResult<Option<AttemptRecord>> {
    Ok(sqlx::query_as::<_, AttemptRecord>(&format!(
        "INSERT INTO quiz_attempts (quiz_id, user_id, total_questions)
         VALUES ($1, $2, $3)
         ON CONFLICT (user_id, quiz_id) WHERE status = 'in_progress' DO NOTHING
         RETURNING {ATTEMPT_COLS}"
    ))
    .bind(quiz_id)
    .bind(user_id)
    .bind(total_questions)
    .fetch_optional(ex)
    .await?)
}

pub async fn get_attempt<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<AttemptRecord>> {
    Ok(sqlx::query_as::<_, AttemptRecord>(&format!("SELECT {ATTEMPT_COLS} FROM quiz_attempts WHERE id = $1"))
        .bind(id)
        .fetch_optional(ex)
        .await?)
}

pub async fn get_attempt_for_update<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<AttemptRecord>> {
    Ok(sqlx::query_as::<_, AttemptRecord>(&format!(
        "SELECT {ATTEMPT_COLS} FROM quiz_attempts WHERE id = $1 FOR UPDATE"
    ))
    .bind(id)
    .fetch_optional(ex)
    .await?)
}

pub async fn increment_answered<'e>(ex: impl PgExecutor<'e>, attempt_id: Uuid) -> AppResult<i32> {
    Ok(sqlx::query_scalar::<_, i32>(
        "UPDATE quiz_attempts SET answered_questions = answered_questions + 1
         WHERE id = $1 RETURNING answered_questions",
    )
    .bind(attempt_id)
    .fetch_one(ex)
    .await?)
}

#[allow(clippy::too_many_arguments)]
pub async fn finalize_attempt<'e>(
    ex: impl PgExecutor<'e>,
    attempt_id: Uuid,
    correct_answers: i32,
    score: i32,
    percentage: f64,
    earned_xp: i32,
    summary: &ResultSummary,
) -> AppResult<AttemptRecord> {
    Ok(sqlx::query_as::<_, AttemptRecord>(&format!(
        "UPDATE quiz_attempts SET
            status = 'submitted',
            submitted_at = NOW(),
            correct_answers = $2,
            score = $3,
            percentage = $4::float8,
            earned_xp = $5,
            time_spent_seconds = GREATEST(0, EXTRACT(EPOCH FROM (NOW() - started_at))::int),
            result_summary = $6
         WHERE id = $1
         RETURNING {ATTEMPT_COLS}"
    ))
    .bind(attempt_id)
    .bind(correct_answers)
    .bind(score)
    .bind(percentage)
    .bind(earned_xp)
    .bind(Json(summary))
    .fetch_one(ex)
    .await?)
}

// ---- answers --------------------------------------------------------------------

/// Insert an answer; `None` means this question was already answered (answers are final).
pub async fn insert_answer<'e>(
    ex: impl PgExecutor<'e>,
    attempt_id: Uuid,
    question_id: Uuid,
    option_id: Option<Uuid>,
    is_correct: bool,
    points_awarded: i32,
    time_spent_seconds: Option<i32>,
) -> AppResult<Option<AnswerRecord>> {
    Ok(sqlx::query_as::<_, AnswerRecord>(
        "INSERT INTO quiz_answers
            (attempt_id, question_id, selected_option_id, is_correct, points_awarded, time_spent_seconds)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (attempt_id, question_id) DO NOTHING
         RETURNING id, attempt_id, question_id, selected_option_id, is_correct, points_awarded,
                   time_spent_seconds, answered_at",
    )
    .bind(attempt_id)
    .bind(question_id)
    .bind(option_id)
    .bind(is_correct)
    .bind(points_awarded)
    .bind(time_spent_seconds)
    .fetch_optional(ex)
    .await?)
}

pub async fn list_answers<'e>(ex: impl PgExecutor<'e>, attempt_id: Uuid) -> AppResult<Vec<AnswerRecord>> {
    Ok(sqlx::query_as::<_, AnswerRecord>(
        "SELECT id, attempt_id, question_id, selected_option_id, is_correct, points_awarded,
                time_spent_seconds, answered_at
         FROM quiz_answers WHERE attempt_id = $1 ORDER BY answered_at",
    )
    .bind(attempt_id)
    .fetch_all(ex)
    .await?)
}

pub async fn correct_option_id<'e>(ex: impl PgExecutor<'e>, question_id: Uuid) -> AppResult<Option<Uuid>> {
    Ok(sqlx::query_scalar::<_, Uuid>("SELECT id FROM question_options WHERE question_id = $1 AND is_correct")
        .bind(question_id)
        .fetch_optional(ex)
        .await?)
}

pub async fn option_belongs_to_question<'e>(
    ex: impl PgExecutor<'e>,
    option_id: Uuid,
    question_id: Uuid,
) -> AppResult<Option<bool>> {
    Ok(sqlx::query_scalar::<_, bool>("SELECT is_correct FROM question_options WHERE id = $1 AND question_id = $2")
        .bind(option_id)
        .bind(question_id)
        .fetch_optional(ex)
        .await?)
}

// ---- daily usage ------------------------------------------------------------------

/// Atomically claim one of the day's free-quiz slots. `false` => limit reached.
/// A single statement, so concurrent starts cannot exceed the limit.
pub async fn claim_quiz_slot<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    date: NaiveDate,
    limit: i32,
) -> AppResult<bool> {
    let claimed = sqlx::query_scalar::<_, i32>(
        "INSERT INTO daily_usage (user_id, usage_date, quizzes_started)
         VALUES ($1, $2, 1)
         ON CONFLICT (user_id, usage_date) DO UPDATE
            SET quizzes_started = daily_usage.quizzes_started + 1
            WHERE daily_usage.quizzes_started < $3
         RETURNING quizzes_started",
    )
    .bind(user_id)
    .bind(date)
    .bind(limit)
    .fetch_optional(ex)
    .await?;
    Ok(claimed.is_some())
}

pub async fn add_questions_answered<'e>(ex: impl PgExecutor<'e>, user_id: Uuid, date: NaiveDate) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO daily_usage (user_id, usage_date, questions_answered)
         VALUES ($1, $2, 1)
         ON CONFLICT (user_id, usage_date) DO UPDATE
            SET questions_answered = daily_usage.questions_answered + 1",
    )
    .bind(user_id)
    .bind(date)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn quizzes_started_on<'e>(ex: impl PgExecutor<'e>, user_id: Uuid, date: NaiveDate) -> AppResult<i32> {
    Ok(sqlx::query_scalar::<_, i32>("SELECT quizzes_started FROM daily_usage WHERE user_id = $1 AND usage_date = $2")
        .bind(user_id)
        .bind(date)
        .fetch_optional(ex)
        .await?
        .unwrap_or(0))
}

/// `(answered, correct)` between `[from, to)`.
pub async fn answer_counts_between<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<(i64, i64)> {
    Ok(sqlx::query_as::<_, (i64, i64)>(
        "SELECT COUNT(*), COUNT(*) FILTER (WHERE a.is_correct)
         FROM quiz_answers a JOIN quiz_attempts t ON t.id = a.attempt_id
         WHERE t.user_id = $1 AND a.answered_at >= $2 AND a.answered_at < $3",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .fetch_one(ex)
    .await?)
}

/// Number of quiz attempts completed between `[from, to)`.
pub async fn completed_quizzes_between<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<i64> {
    Ok(sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM quiz_attempts
         WHERE user_id = $1 AND status = 'submitted'
           AND submitted_at >= $2 AND submitted_at < $3",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .fetch_one(ex)
    .await?)
}

pub async fn get_quiz_question<'e>(
    ex: impl PgExecutor<'e>,
    quiz_id: Uuid,
    question_id: Uuid,
) -> AppResult<Option<QuizQuestionRecord>> {
    Ok(sqlx::query_as::<_, QuizQuestionRecord>(
        "SELECT qq.question_id, qq.question_order, qq.points,
                q.concept_id, c.name AS concept_name,
                q.question_text, q.question_type, q.difficulty, q.explanation, q.estimated_time_seconds
         FROM quiz_questions qq
         JOIN questions q ON q.id = qq.question_id
         JOIN concepts  c ON c.id = q.concept_id
         WHERE qq.quiz_id = $1 AND qq.question_id = $2",
    )
    .bind(quiz_id)
    .bind(question_id)
    .fetch_optional(ex)
    .await?)
}

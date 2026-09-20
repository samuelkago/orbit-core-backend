use chrono::NaiveDate;
use sqlx::PgExecutor;
use uuid::Uuid;

use super::{
    model::{MasteryDetail, SubjectMastery},
    streak::StreakState,
};
use crate::error::AppResult;

/// Current mastery for a concept, row-locked for the rest of the transaction.
pub async fn lock_mastery<'e>(ex: impl PgExecutor<'e>, user_id: Uuid, concept_id: Uuid) -> AppResult<Option<f64>> {
    Ok(sqlx::query_scalar::<_, f64>(
        "SELECT mastery_score::float8 FROM learner_mastery
         WHERE user_id = $1 AND concept_id = $2 FOR UPDATE",
    )
    .bind(user_id)
    .bind(concept_id)
    .fetch_optional(ex)
    .await?)
}

/// Insert or update mastery. `questions`/`correct` are added to the running counters.
pub async fn upsert_mastery<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    concept_id: Uuid,
    new_score: f64,
    latest_score: f64,
    questions: i32,
    correct: i32,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO learner_mastery
            (user_id, concept_id, mastery_score, attempts, correct_attempts, incorrect_attempts,
             last_score, best_score, last_attempted_at)
         VALUES ($1, $2, $3::float8, $4, $5, $4 - $5, $6::float8, $6::float8, NOW())
         ON CONFLICT (user_id, concept_id) DO UPDATE SET
            mastery_score      = EXCLUDED.mastery_score,
            attempts           = learner_mastery.attempts + EXCLUDED.attempts,
            correct_attempts   = learner_mastery.correct_attempts + EXCLUDED.correct_attempts,
            incorrect_attempts = learner_mastery.incorrect_attempts + EXCLUDED.incorrect_attempts,
            last_score         = EXCLUDED.last_score,
            best_score         = GREATEST(COALESCE(learner_mastery.best_score, 0), EXCLUDED.best_score),
            last_attempted_at  = NOW()",
    )
    .bind(user_id)
    .bind(concept_id)
    .bind(new_score)
    .bind(questions)
    .bind(correct)
    .bind(latest_score)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn list_mastery<'e>(ex: impl PgExecutor<'e>, user_id: Uuid) -> AppResult<Vec<MasteryDetail>> {
    Ok(sqlx::query_as::<_, MasteryDetail>(
        "SELECT c.id AS concept_id, c.name AS concept_name,
                t.id AS topic_id,   t.name AS topic_name,
                s.id AS subject_id, s.name AS subject_name,
                m.mastery_score::float8 AS mastery_score,
                m.attempts, m.correct_attempts, m.incorrect_attempts,
                m.last_score::float8 AS last_score,
                m.best_score::float8 AS best_score,
                m.last_attempted_at
         FROM learner_mastery m
         JOIN concepts c ON c.id = m.concept_id
         JOIN topics   t ON t.id = c.topic_id
         JOIN subjects s ON s.id = t.subject_id
         WHERE m.user_id = $1
         ORDER BY s.name, t.name, c.name",
    )
    .bind(user_id)
    .fetch_all(ex)
    .await?)
}

/// Average mastery per subject across the concepts the learner has practised.
pub async fn subject_mastery<'e>(ex: impl PgExecutor<'e>, user_id: Uuid) -> AppResult<Vec<SubjectMastery>> {
    Ok(sqlx::query_as::<_, SubjectMastery>(
        "SELECT s.id AS subject_id, s.name AS subject_name,
                AVG(m.mastery_score)::float8 AS mastery_percent,
                COUNT(*) AS concepts_practiced
         FROM learner_mastery m
         JOIN concepts c ON c.id = m.concept_id
         JOIN topics   t ON t.id = c.topic_id
         JOIN subjects s ON s.id = t.subject_id
         WHERE m.user_id = $1
         GROUP BY s.id, s.name
         ORDER BY s.name",
    )
    .bind(user_id)
    .fetch_all(ex)
    .await?)
}

#[derive(sqlx::FromRow)]
struct StreakRow {
    current_streak: i32,
    longest_streak: i32,
    last_activity_date: Option<NaiveDate>,
}

impl From<StreakRow> for StreakState {
    fn from(r: StreakRow) -> Self {
        StreakState { current: r.current_streak, longest: r.longest_streak, last_activity: r.last_activity_date }
    }
}

pub async fn get_streak<'e>(ex: impl PgExecutor<'e>, user_id: Uuid) -> AppResult<StreakState> {
    let row = sqlx::query_as::<_, StreakRow>(
        "SELECT current_streak, longest_streak, last_activity_date
         FROM learner_streaks WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(ex)
    .await?;
    Ok(row.map(Into::into).unwrap_or_default())
}

/// Read the streak row-locked, creating it first if the learner has none yet.
pub async fn lock_streak(conn: &mut sqlx::PgConnection, user_id: Uuid) -> AppResult<StreakState> {
    sqlx::query("INSERT INTO learner_streaks (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    let row = sqlx::query_as::<_, StreakRow>(
        "SELECT current_streak, longest_streak, last_activity_date
         FROM learner_streaks WHERE user_id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(row.into())
}

pub async fn save_streak<'e>(ex: impl PgExecutor<'e>, user_id: Uuid, s: StreakState) -> AppResult<()> {
    sqlx::query(
        "UPDATE learner_streaks
         SET current_streak = $2, longest_streak = $3, last_activity_date = $4
         WHERE user_id = $1",
    )
    .bind(user_id)
    .bind(s.current)
    .bind(s.longest)
    .bind(s.last_activity)
    .execute(ex)
    .await?;
    Ok(())
}

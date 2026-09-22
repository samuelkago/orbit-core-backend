use sqlx::PgExecutor;
use uuid::Uuid;

use super::model::{OptionRecord, QuestionFilter, QuestionRecord};
use crate::error::AppResult;

const Q_COLS: &str = "id, concept_id, question_text, question_type, difficulty, explanation, points,
                      estimated_time_seconds, is_published, created_by, created_at, updated_at";

#[allow(clippy::too_many_arguments)]
pub async fn insert_question<'e>(
    ex: impl PgExecutor<'e>,
    concept_id: Uuid,
    text: &str,
    difficulty: &str,
    explanation: Option<&str>,
    points: i32,
    estimated_time_seconds: Option<i32>,
    is_published: bool,
    created_by: Uuid,
) -> AppResult<QuestionRecord> {
    Ok(sqlx::query_as::<_, QuestionRecord>(&format!(
        "INSERT INTO questions
            (concept_id, question_text, difficulty, explanation, points, estimated_time_seconds,
             is_published, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING {Q_COLS}"
    ))
    .bind(concept_id)
    .bind(text)
    .bind(difficulty)
    .bind(explanation)
    .bind(points)
    .bind(estimated_time_seconds)
    .bind(is_published)
    .bind(created_by)
    .fetch_one(ex)
    .await?)
}

pub async fn insert_option<'e>(
    ex: impl PgExecutor<'e>,
    question_id: Uuid,
    order: i32,
    text: &str,
    is_correct: bool,
) -> AppResult<OptionRecord> {
    Ok(sqlx::query_as::<_, OptionRecord>(
        "INSERT INTO question_options (question_id, option_text, option_order, is_correct)
         VALUES ($1, $2, $3, $4)
         RETURNING id, question_id, option_text, option_order, is_correct",
    )
    .bind(question_id)
    .bind(text)
    .bind(order)
    .bind(is_correct)
    .fetch_one(ex)
    .await?)
}

pub async fn get_question<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<QuestionRecord>> {
    Ok(sqlx::query_as::<_, QuestionRecord>(&format!("SELECT {Q_COLS} FROM questions WHERE id = $1"))
        .bind(id)
        .fetch_optional(ex)
        .await?)
}

pub async fn list_questions<'e>(
    ex: impl PgExecutor<'e>,
    filter: &QuestionFilter,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<QuestionRecord>> {
    Ok(sqlx::query_as::<_, QuestionRecord>(&format!(
        "SELECT {Q_COLS} FROM questions
         WHERE ($1::uuid IS NULL OR concept_id = $1)
           AND ($2::bool IS NULL OR is_published = $2)
         ORDER BY created_at DESC, id
         LIMIT $3 OFFSET $4"
    ))
    .bind(filter.concept_id)
    .bind(filter.is_published)
    .bind(limit)
    .bind(offset)
    .fetch_all(ex)
    .await?)
}

pub async fn count_questions<'e>(ex: impl PgExecutor<'e>, filter: &QuestionFilter) -> AppResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COUNT(*) FROM questions
         WHERE ($1::uuid IS NULL OR concept_id = $1)
           AND ($2::bool IS NULL OR is_published = $2)",
    )
    .bind(filter.concept_id)
    .bind(filter.is_published)
    .fetch_one(ex)
    .await?)
}

/// Batch-load options for many questions in one query (avoids N+1).
pub async fn options_for_questions<'e>(ex: impl PgExecutor<'e>, ids: &[Uuid]) -> AppResult<Vec<OptionRecord>> {
    Ok(sqlx::query_as::<_, OptionRecord>(
        "SELECT id, question_id, option_text, option_order, is_correct
         FROM question_options WHERE question_id = ANY($1)
         ORDER BY question_id, option_order",
    )
    .bind(ids)
    .fetch_all(ex)
    .await?)
}

pub async fn publish_question<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<QuestionRecord>> {
    Ok(sqlx::query_as::<_, QuestionRecord>(&format!(
        "UPDATE questions SET is_published = TRUE WHERE id = $1 RETURNING {Q_COLS}"
    ))
    .bind(id)
    .fetch_optional(ex)
    .await?)
}

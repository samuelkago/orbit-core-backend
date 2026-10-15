use sqlx::{types::Json, PgExecutor};
use uuid::Uuid;

use super::model::*;
use crate::error::AppResult;

const DRAFT_SELECT: &str = "SELECT d.id, d.batch_id, d.grade_id, g.name AS grade_name, d.subject_id,
        s.name AS subject_name, d.strand, d.sub_strand, d.title, d.description, d.difficulty, d.status,
        d.generator, d.reviewer_id, d.reviewer_notes, d.reviewed_at, d.published_quiz_id, d.created_at,
        (SELECT COUNT(*) FROM quiz_draft_questions q WHERE q.draft_id = d.id AND NOT q.excluded) AS question_count,
        (SELECT COUNT(*) FROM quiz_draft_questions q WHERE q.draft_id = d.id AND NOT q.excluded
            AND (COALESCE((q.checks->>'duplicate_flag')::bool, FALSE)
              OR NOT COALESCE((q.checks->>'answer_key_consistent')::bool, TRUE)
              OR COALESCE((q.checks->>'too_similar_to_source')::bool, FALSE)
              OR COALESCE((q.checks->>'profanity_flag')::bool, FALSE)
              OR NOT COALESCE((q.checks->>'reading_level_ok')::bool, TRUE)
              OR COALESCE((q.checks->>'grounded_score')::float8, 1.0) < 0.5)) AS flagged_count
    FROM quiz_drafts d
    JOIN grades g ON g.id = d.grade_id
    JOIN subjects s ON s.id = d.subject_id";

const QUESTION_COLS: &str = "id, draft_id, position, question_text, options, correct_index, explanation, hint,
    difficulty, bloom_level, learning_outcome_ref, concept_name, source_refs, checks, excluded";

pub async fn grade_id_by_code<'e>(ex: impl PgExecutor<'e>, code: &str) -> AppResult<Option<Uuid>> {
    Ok(sqlx::query_scalar("SELECT id FROM grades WHERE code = $1").bind(code).fetch_optional(ex).await?)
}

pub async fn subject_id_by_code<'e>(ex: impl PgExecutor<'e>, code: &str) -> AppResult<Option<Uuid>> {
    Ok(sqlx::query_scalar("SELECT id FROM subjects WHERE code = $1").bind(code).fetch_optional(ex).await?)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_draft<'e>(
    ex: impl PgExecutor<'e>,
    batch_id: Option<Uuid>,
    content_hash: &str,
    grade_id: Uuid,
    subject_id: Uuid,
    strand: &str,
    sub_strand: Option<&str>,
    title: &str,
    description: Option<&str>,
    difficulty: &str,
    generator: &serde_json::Value,
) -> AppResult<Option<Uuid>> {
    Ok(sqlx::query_scalar(
        "INSERT INTO quiz_drafts
            (batch_id, content_hash, grade_id, subject_id, strand, sub_strand, title, description,
             difficulty, generator)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         ON CONFLICT (content_hash) DO NOTHING
         RETURNING id",
    )
    .bind(batch_id)
    .bind(content_hash)
    .bind(grade_id)
    .bind(subject_id)
    .bind(strand)
    .bind(sub_strand)
    .bind(title)
    .bind(description)
    .bind(difficulty)
    .bind(Json(generator))
    .fetch_optional(ex)
    .await?)
}

pub async fn draft_id_by_hash<'e>(ex: impl PgExecutor<'e>, hash: &str) -> AppResult<Option<Uuid>> {
    Ok(sqlx::query_scalar("SELECT id FROM quiz_drafts WHERE content_hash = $1").bind(hash).fetch_optional(ex).await?)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_draft_question<'e>(
    ex: impl PgExecutor<'e>,
    draft_id: Uuid,
    position: i32,
    q: &IngestQuestion,
    options: &[String],
    difficulty: &str,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO quiz_draft_questions
            (draft_id, position, question_text, options, correct_index, explanation, hint, difficulty,
             bloom_level, learning_outcome_ref, concept_name, source_refs, checks)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(draft_id)
    .bind(position)
    .bind(&q.question_text)
    .bind(Json(options))
    .bind(q.correct_index)
    .bind(&q.explanation)
    .bind(&q.hint)
    .bind(difficulty)
    .bind(&q.bloom_level)
    .bind(&q.learning_outcome_ref)
    .bind(&q.concept)
    .bind(Json(if q.source_refs.is_null() { serde_json::json!([]) } else { q.source_refs.clone() }))
    .bind(Json(if q.checks.is_null() { serde_json::json!({}) } else { q.checks.clone() }))
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn insert_event<'e>(
    ex: impl PgExecutor<'e>,
    draft_id: Uuid,
    from: Option<&str>,
    to: &str,
    actor: Option<Uuid>,
    note: Option<&str>,
) -> AppResult<()> {
    sqlx::query("INSERT INTO quiz_draft_events (draft_id, from_status, to_status, actor_id, note) VALUES ($1,$2,$3,$4,$5)")
        .bind(draft_id)
        .bind(from)
        .bind(to)
        .bind(actor)
        .bind(note)
        .execute(ex)
        .await?;
    Ok(())
}

pub async fn get_draft<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<DraftRecord>> {
    Ok(sqlx::query_as::<_, DraftRecord>(&format!("{DRAFT_SELECT} WHERE d.id = $1")).bind(id).fetch_optional(ex).await?)
}

/// Lock the draft row for the duration of the caller's transaction.
pub async fn lock_draft_status<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar("SELECT status FROM quiz_drafts WHERE id = $1 FOR UPDATE").bind(id).fetch_optional(ex).await?)
}

pub async fn list_drafts<'e>(
    ex: impl PgExecutor<'e>,
    f: &DraftFilter,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<DraftRecord>> {
    Ok(sqlx::query_as::<_, DraftRecord>(&format!(
        "{DRAFT_SELECT}
         WHERE ($1::text IS NULL OR d.status = $1)
           AND ($2::uuid IS NULL OR d.grade_id = $2)
           AND ($3::uuid IS NULL OR d.subject_id = $3)
         ORDER BY d.created_at DESC, d.id
         LIMIT $4 OFFSET $5"
    ))
    .bind(f.status.map(|s| s.as_str()))
    .bind(f.grade_id)
    .bind(f.subject_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(ex)
    .await?)
}

pub async fn count_drafts<'e>(ex: impl PgExecutor<'e>, f: &DraftFilter) -> AppResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COUNT(*) FROM quiz_drafts d
         WHERE ($1::text IS NULL OR d.status = $1)
           AND ($2::uuid IS NULL OR d.grade_id = $2)
           AND ($3::uuid IS NULL OR d.subject_id = $3)",
    )
    .bind(f.status.map(|s| s.as_str()))
    .bind(f.grade_id)
    .bind(f.subject_id)
    .fetch_one(ex)
    .await?)
}

pub async fn list_draft_questions<'e>(ex: impl PgExecutor<'e>, draft_id: Uuid) -> AppResult<Vec<DraftQuestionRecord>> {
    Ok(sqlx::query_as::<_, DraftQuestionRecord>(&format!(
        "SELECT {QUESTION_COLS} FROM quiz_draft_questions WHERE draft_id = $1 ORDER BY position"
    ))
    .bind(draft_id)
    .fetch_all(ex)
    .await?)
}

pub async fn get_draft_question<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<DraftQuestionRecord>> {
    Ok(sqlx::query_as::<_, DraftQuestionRecord>(&format!(
        "SELECT {QUESTION_COLS} FROM quiz_draft_questions WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(ex)
    .await?)
}

pub async fn update_draft_question<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    text: &str,
    options: &[String],
    correct_index: i32,
    explanation: Option<&str>,
    hint: Option<&str>,
    excluded: bool,
) -> AppResult<()> {
    sqlx::query(
        "UPDATE quiz_draft_questions
         SET question_text = $2, options = $3, correct_index = $4, explanation = $5, hint = $6, excluded = $7
         WHERE id = $1",
    )
    .bind(id)
    .bind(text)
    .bind(Json(options))
    .bind(correct_index)
    .bind(explanation)
    .bind(hint)
    .bind(excluded)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn list_events<'e>(ex: impl PgExecutor<'e>, draft_id: Uuid) -> AppResult<Vec<DraftEventRecord>> {
    Ok(sqlx::query_as::<_, DraftEventRecord>(
        "SELECT from_status, to_status, actor_id, note, created_at
         FROM quiz_draft_events WHERE draft_id = $1 ORDER BY created_at",
    )
    .bind(draft_id)
    .fetch_all(ex)
    .await?)
}

pub async fn set_review<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    status: &str,
    reviewer: Uuid,
    notes: Option<&str>,
) -> AppResult<()> {
    sqlx::query(
        "UPDATE quiz_drafts SET status = $2, reviewer_id = $3, reviewer_notes = $4, reviewed_at = NOW()
         WHERE id = $1",
    )
    .bind(id)
    .bind(status)
    .bind(reviewer)
    .bind(notes)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn set_published_quiz<'e>(ex: impl PgExecutor<'e>, id: Uuid, quiz_id: Uuid) -> AppResult<()> {
    sqlx::query("UPDATE quiz_drafts SET published_quiz_id = $2 WHERE id = $1").bind(id).bind(quiz_id).execute(ex).await?;
    Ok(())
}

// ---- publishing helpers (run inside the approval transaction) --------------------------

pub async fn upsert_topic<'e>(ex: impl PgExecutor<'e>, grade_id: Uuid, subject_id: Uuid, name: &str) -> AppResult<Uuid> {
    Ok(sqlx::query_scalar(
        "INSERT INTO topics (grade_id, subject_id, name) VALUES ($1, $2, $3)
         ON CONFLICT (grade_id, subject_id, name) DO UPDATE SET name = EXCLUDED.name
         RETURNING id",
    )
    .bind(grade_id)
    .bind(subject_id)
    .bind(name)
    .fetch_one(ex)
    .await?)
}

pub async fn upsert_concept<'e>(
    ex: impl PgExecutor<'e>,
    topic_id: Uuid,
    name: &str,
    description: Option<&str>,
) -> AppResult<Uuid> {
    Ok(sqlx::query_scalar(
        "INSERT INTO concepts (topic_id, name, description) VALUES ($1, $2, $3)
         ON CONFLICT (topic_id, name) DO UPDATE SET name = EXCLUDED.name
         RETURNING id",
    )
    .bind(topic_id)
    .bind(name)
    .bind(description)
    .fetch_one(ex)
    .await?)
}

pub async fn mark_quiz_ai_generated<'e>(ex: impl PgExecutor<'e>, quiz_id: Uuid) -> AppResult<()> {
    sqlx::query("UPDATE quizzes SET ai_generated = TRUE WHERE id = $1").bind(quiz_id).execute(ex).await?;
    Ok(())
}

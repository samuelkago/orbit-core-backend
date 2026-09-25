use sqlx::PgExecutor;
use uuid::Uuid;

use super::model::{Concept, Grade, Subject, Topic};
use crate::error::AppResult;

pub async fn list_grades<'e>(ex: impl PgExecutor<'e>) -> AppResult<Vec<Grade>> {
    Ok(sqlx::query_as::<_, Grade>(
        "SELECT id, name, code, level_number, created_at FROM grades ORDER BY level_number, name",
    )
    .fetch_all(ex)
    .await?)
}

pub async fn get_grade<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<Grade>> {
    Ok(sqlx::query_as::<_, Grade>("SELECT id, name, code, level_number, created_at FROM grades WHERE id = $1")
        .bind(id)
        .fetch_optional(ex)
        .await?)
}

pub async fn list_subjects_for_grade<'e>(ex: impl PgExecutor<'e>, grade_id: Uuid) -> AppResult<Vec<Subject>> {
    Ok(sqlx::query_as::<_, Subject>(
        "SELECT s.id, s.name, s.code, s.description, s.created_at
         FROM subjects s JOIN grade_subjects gs ON gs.subject_id = s.id
         WHERE gs.grade_id = $1 AND gs.is_active = TRUE ORDER BY s.name",
    )
    .bind(grade_id)
    .fetch_all(ex)
    .await?)
}

pub async fn list_topics<'e>(ex: impl PgExecutor<'e>, grade_id: Uuid, subject_id: Uuid) -> AppResult<Vec<Topic>> {
    Ok(sqlx::query_as::<_, Topic>(
        "SELECT id, grade_id, subject_id, name, description, created_at
         FROM topics WHERE grade_id = $1 AND subject_id = $2 ORDER BY name",
    )
    .bind(grade_id)
    .bind(subject_id)
    .fetch_all(ex)
    .await?)
}

pub async fn list_concepts<'e>(ex: impl PgExecutor<'e>, topic_id: Uuid) -> AppResult<Vec<Concept>> {
    Ok(sqlx::query_as::<_, Concept>(
        "SELECT id, topic_id, name, description, created_at
         FROM concepts WHERE topic_id = $1 ORDER BY name",
    )
    .bind(topic_id)
    .fetch_all(ex)
    .await?)
}

pub async fn insert_grade<'e>(ex: impl PgExecutor<'e>, name: &str, code: &str, level: i32) -> AppResult<Grade> {
    Ok(sqlx::query_as::<_, Grade>(
        "INSERT INTO grades (name, code, level_number) VALUES ($1, $2, $3)
         RETURNING id, name, code, level_number, created_at",
    )
    .bind(name)
    .bind(code)
    .bind(level)
    .fetch_one(ex)
    .await?)
}

pub async fn insert_subject<'e>(
    ex: impl PgExecutor<'e>,
    name: &str,
    code: &str,
    description: Option<&str>,
) -> AppResult<Subject> {
    Ok(sqlx::query_as::<_, Subject>(
        "INSERT INTO subjects (name, code, description) VALUES ($1, $2, $3)
         RETURNING id, name, code, description, created_at",
    )
    .bind(name)
    .bind(code)
    .bind(description)
    .fetch_one(ex)
    .await?)
}

pub async fn link_subject_to_grade<'e>(ex: impl PgExecutor<'e>, grade_id: Uuid, subject_id: Uuid) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO grade_subjects (grade_id, subject_id, is_active) VALUES ($1, $2, TRUE)
         ON CONFLICT (grade_id, subject_id) DO UPDATE SET is_active = TRUE",
    )
    .bind(grade_id)
    .bind(subject_id)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn is_subject_in_grade<'e>(ex: impl PgExecutor<'e>, grade_id: Uuid, subject_id: Uuid) -> AppResult<bool> {
    Ok(sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
            SELECT 1 FROM grade_subjects
            WHERE grade_id = $1 AND subject_id = $2 AND is_active = TRUE
         )",
    )
    .bind(grade_id)
    .bind(subject_id)
    .fetch_one(ex)
    .await?)
}

pub async fn get_subject<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<Subject>> {
    Ok(sqlx::query_as::<_, Subject>("SELECT id, name, code, description, created_at FROM subjects WHERE id = $1")
        .bind(id)
        .fetch_optional(ex)
        .await?)
}

pub async fn insert_topic<'e>(
    ex: impl PgExecutor<'e>,
    grade_id: Uuid,
    subject_id: Uuid,
    name: &str,
    description: Option<&str>,
) -> AppResult<Topic> {
    Ok(sqlx::query_as::<_, Topic>(
        "INSERT INTO topics (grade_id, subject_id, name, description) VALUES ($1, $2, $3, $4)
         RETURNING id, grade_id, subject_id, name, description, created_at",
    )
    .bind(grade_id)
    .bind(subject_id)
    .bind(name)
    .bind(description)
    .fetch_one(ex)
    .await?)
}

pub async fn insert_concept<'e>(
    ex: impl PgExecutor<'e>,
    topic_id: Uuid,
    name: &str,
    description: Option<&str>,
) -> AppResult<Concept> {
    Ok(sqlx::query_as::<_, Concept>(
        "INSERT INTO concepts (topic_id, name, description) VALUES ($1, $2, $3)
         RETURNING id, topic_id, name, description, created_at",
    )
    .bind(topic_id)
    .bind(name)
    .bind(description)
    .fetch_one(ex)
    .await?)
}

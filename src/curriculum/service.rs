use sqlx::PgPool;
use uuid::Uuid;

use super::{model::*, repository};
use crate::{
    error::{AppError, AppResult},
    validation,
};

#[derive(Clone)]
pub struct CurriculumService {
    pool: PgPool,
}

impl CurriculumService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    // ---- reads (learner-facing) -------------------------------------------------

    pub async fn grades(&self) -> AppResult<Vec<Grade>> {
        repository::list_grades(&self.pool).await
    }

    pub async fn grade(&self, id: Uuid) -> AppResult<Grade> {
        repository::get_grade(&self.pool, id).await?.ok_or(AppError::NotFound("grade"))
    }

    pub async fn subject(&self, id: Uuid) -> AppResult<Subject> {
        repository::get_subject(&self.pool, id).await?.ok_or(AppError::NotFound("subject"))
    }

    pub async fn subjects(&self, grade_id: Uuid) -> AppResult<Vec<Subject>> {
        repository::list_subjects_for_grade(&self.pool, grade_id).await
    }

    pub async fn topics(&self, grade_id: Uuid, subject_id: Uuid) -> AppResult<Vec<Topic>> {
        repository::list_topics(&self.pool, grade_id, subject_id).await
    }

    pub async fn concepts(&self, topic_id: Uuid) -> AppResult<Vec<Concept>> {
        repository::list_concepts(&self.pool, topic_id).await
    }

    // ---- writes (admin) ---------------------------------------------------------

    pub async fn create_grade(&self, cmd: CreateGradeCmd) -> AppResult<Grade> {
        let name = validation::required_text("name", &cmd.name, 100)?;
        let code = validation::code("code", &cmd.code)?;
        let level = validation::int_in_range("levelNumber", cmd.level_number, 0, 30)?;
        repository::insert_grade(&self.pool, &name, &code, level)
            .await
            .map_err(|e| conflict_as(e, "a grade with this code already exists"))
    }

    pub async fn create_subject(&self, cmd: CreateSubjectCmd) -> AppResult<Subject> {
        let name = validation::required_text("name", &cmd.name, 100)?;
        let code = validation::code("code", &cmd.code)?;
        let description = validation::optional_text("description", cmd.description.as_deref(), 2000)?;

        let mut tx = self.pool.begin().await?;
        let subject = repository::insert_subject(&mut *tx, &name, &code, description.as_deref())
            .await
            .map_err(|e| conflict_as(e, "a subject with this code already exists"))?;
        for grade_id in cmd.grade_ids {
            repository::link_subject_to_grade(&mut *tx, grade_id, subject.id).await?;
        }
        tx.commit().await?;
        Ok(subject)
    }

    pub async fn assign_subject_to_grade(&self, grade_id: Uuid, subject_id: Uuid) -> AppResult<Subject> {
        let subject = repository::get_subject(&self.pool, subject_id).await?.ok_or(AppError::NotFound("subject"))?;
        repository::link_subject_to_grade(&self.pool, grade_id, subject_id).await?;
        Ok(subject)
    }

    pub async fn create_topic(&self, cmd: CreateTopicCmd) -> AppResult<Topic> {
        let name = validation::required_text("name", &cmd.name, 200)?;
        let description = validation::optional_text("description", cmd.description.as_deref(), 2000)?;

        if !repository::is_subject_in_grade(&self.pool, cmd.grade_id, cmd.subject_id).await? {
            return Err(AppError::validation(
                "this subject is not offered in this grade; call assignSubjectToGrade first",
            ));
        }
        repository::insert_topic(&self.pool, cmd.grade_id, cmd.subject_id, &name, description.as_deref())
            .await
            .map_err(|e| conflict_as(e, "a topic with this name already exists for this grade and subject"))
    }

    pub async fn create_concept(&self, cmd: CreateConceptCmd) -> AppResult<Concept> {
        let name = validation::required_text("name", &cmd.name, 200)?;
        let description = validation::optional_text("description", cmd.description.as_deref(), 2000)?;
        repository::insert_concept(&self.pool, cmd.topic_id, &name, description.as_deref())
            .await
            .map_err(|e| conflict_as(e, "a concept with this name already exists in this topic"))
    }
}

/// Replace the generic conflict message with a domain-specific one.
fn conflict_as(err: AppError, msg: &str) -> AppError {
    match err {
        AppError::Conflict(_) => AppError::Conflict(msg.to_string()),
        AppError::Validation(_) => AppError::validation("the referenced grade, subject or topic does not exist"),
        other => other,
    }
}

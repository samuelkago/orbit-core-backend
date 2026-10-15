use crate::{
    admin::{model::*, repository},
    error::{AppError, AppResult},
};
use sqlx::PgPool;
use uuid::Uuid;
#[derive(Clone)]
pub struct AdminService {
    pool: PgPool,
}
impl AdminService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
    pub async fn students(
        &self,
        search: Option<&str>,
        status: Option<&str>,
        tier: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> AppResult<(Vec<StudentSummary>, i64)> {
        Ok(tokio::try_join!(
            repository::students(&self.pool, search, status, tier, limit, offset),
            repository::students_count(&self.pool, search, status, tier)
        )?)
    }
    pub async fn student(
        &self,
        id: Uuid,
    ) -> AppResult<(StudentSummary, Vec<StudentSubject>, Vec<StudentAttempt>, Vec<StudentMastery>, Vec<AdminPayment>)>
    {
        let summary = repository::student(&self.pool, id).await?.ok_or(AppError::NotFound("student"))?;
        let (subjects, attempts, mastery, payments) = tokio::try_join!(
            repository::student_subjects(&self.pool, id),
            repository::student_attempts(&self.pool, id),
            repository::student_mastery(&self.pool, id),
            repository::payments(&self.pool, Some(id), None, None, None, 100, 0)
        )?;
        Ok((summary, subjects, attempts, mastery, payments))
    }
    pub async fn payments(
        &self,
        search: Option<&str>,
        status: Option<&str>,
        product: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> AppResult<(Vec<AdminPayment>, i64)> {
        Ok(tokio::try_join!(
            repository::payments(&self.pool, None, search, status, product, limit, offset),
            repository::payments_count(&self.pool, None, search, status, product)
        )?)
    }
    pub async fn dashboard(&self) -> AppResult<(AdminMetrics, Vec<DailyMetric>)> {
        Ok(tokio::try_join!(repository::metrics(&self.pool), repository::daily_metrics(&self.pool))?)
    }

    /// Move a learner to another grade (e.g. they were placed wrongly or were promoted).
    ///
    /// Subjects must be offered in the new grade. If `subject_ids` is omitted, the learner keeps
    /// the subjects that also exist in the new grade; if none do, the admin must choose some.
    /// Quiz history and mastery are kept. Quizzes of the old grade simply stop being offered.
    pub async fn set_student_grade(
        &self,
        admin_id: Uuid,
        student_id: Uuid,
        grade_id: Uuid,
        subject_ids: Option<Vec<Uuid>>,
    ) -> AppResult<StudentSummary> {
        let mut tx = self.pool.begin().await?;
        let roles = crate::user::repository::roles_for_user(&mut *tx, student_id).await?;
        if !roles.iter().any(|r| r == "learner") {
            return Err(AppError::NotFound("student"));
        }
        let subjects = match subject_ids {
            Some(mut ids) => {
                ids.sort_unstable();
                ids.dedup();
                ids
            }
            None => {
                let current = crate::user::repository::learning_profile(&mut *tx, student_id)
                    .await?
                    .map(|p| p.subject_ids)
                    .unwrap_or_default();
                repository::subjects_offered_in_grade(&mut *tx, grade_id, &current).await?
            }
        };
        if subjects.is_empty() {
            return Err(AppError::validation("choose at least one subject offered in the new grade"));
        }
        crate::user::repository::save_learning_profile(&mut tx, student_id, grade_id, &subjects).await?;
        tx.commit().await?;
        tracing::info!(%admin_id, %student_id, %grade_id, subjects = subjects.len(), "admin changed a student's grade");
        repository::student(&self.pool, student_id).await?.ok_or(AppError::NotFound("student"))
    }
}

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
}

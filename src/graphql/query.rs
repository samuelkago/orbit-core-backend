//! Query resolvers, split by concern and merged into one root.

use async_graphql::{Context, MergedObject, Object, ID};

use super::{parse_id, services, types::*};
use crate::{
    auth::{require_admin, require_auth},
    draft::model::{DraftFilter, DraftStatus},
    error::{ApiError, AppError},
    question::model::QuestionFilter,
    quiz::model::QuizFilter,
    resource::model::ResourceFilter,
    validation,
};

#[derive(MergedObject, Default)]
pub struct QueryRoot(AccountQuery, CurriculumQuery, QuizQuery, ResourceQuery, LearningQuery, AdminQuery);

#[derive(Default)]
pub struct AccountQuery;

#[Object]
impl AccountQuery {
    /// The signed-in user, or null when not authenticated.
    async fn me(&self, ctx: &Context<'_>) -> Result<Option<User>, ApiError> {
        let Some(auth) = ctx.data_opt::<crate::auth::AuthUser>() else {
            return Ok(None);
        };
        let (user, roles) = services(ctx).users.get(auth.id).await?;
        Ok(Some(User::new(user, roles)))
    }

    async fn my_learning_profile(&self, ctx: &Context<'_>) -> Result<Option<LearningProfile>, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).users.learning_profile(user.id).await?.map(Into::into))
    }

    /// The caller's current monthly Premium entitlement.
    async fn my_subscription(&self, ctx: &Context<'_>) -> Result<SubscriptionStatus, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).payments.subscription_status(user.id).await?.into())
    }

    /// Public XP leaderboard. Only usernames and XP are exposed.
    async fn leaderboard(
        &self,
        ctx: &Context<'_>,
        period: Option<LeaderboardPeriod>,
        limit: Option<i32>,
    ) -> Result<Vec<LeaderboardEntry>, ApiError> {
        let limit = limit.unwrap_or(20).clamp(1, 100) as i64;
        let period = period.unwrap_or(LeaderboardPeriod::Overall);
        Ok(services(ctx).users.leaderboard(period.into(), limit).await?.into_iter().map(Into::into).collect())
    }
}

#[derive(Default)]
pub struct CurriculumQuery;

#[Object]
impl CurriculumQuery {
    async fn grades(&self, ctx: &Context<'_>) -> Result<Vec<Grade>, ApiError> {
        Ok(services(ctx).curriculum.grades().await?.into_iter().map(Into::into).collect())
    }

    /// Subjects offered in a grade.
    async fn subjects(&self, ctx: &Context<'_>, grade_id: ID) -> Result<Vec<Subject>, ApiError> {
        let grade_id = parse_id(&grade_id)?;
        Ok(services(ctx).curriculum.subjects(grade_id).await?.into_iter().map(Into::into).collect())
    }

    async fn topics(&self, ctx: &Context<'_>, grade_id: ID, subject_id: ID) -> Result<Vec<Topic>, ApiError> {
        require_auth(ctx)?;
        let (g, s) = (parse_id(&grade_id)?, parse_id(&subject_id)?);
        Ok(services(ctx).curriculum.topics(g, s).await?.into_iter().map(Into::into).collect())
    }

    async fn concepts(&self, ctx: &Context<'_>, topic_id: ID) -> Result<Vec<Concept>, ApiError> {
        require_auth(ctx)?;
        let t = parse_id(&topic_id)?;
        Ok(services(ctx).curriculum.concepts(t).await?.into_iter().map(Into::into).collect())
    }
}

#[derive(Default)]
pub struct ResourceQuery;

#[Object]
impl ResourceQuery {
    /// Published resource metadata. The private document key is never part of this type.
    async fn resources(
        &self,
        ctx: &Context<'_>,
        grade_id: Option<ID>,
        subject_id: Option<ID>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<Vec<LearningResource>, ApiError> {
        let user_id = ctx.data_opt::<crate::auth::AuthUser>().map(|user| user.id);
        let filter = ResourceFilter {
            grade_id: grade_id.as_ref().map(parse_id).transpose()?,
            subject_id: subject_id.as_ref().map(parse_id).transpose()?,
            academic_year: None,
            school_term: None,
            resource_type: None,
            search: None,
            is_published: Some(true),
        };
        let (limit, offset) = validation::page(limit, offset, 50, 100);
        Ok(services(ctx).resources.list(user_id, filter, limit, offset).await?.into_iter().map(Into::into).collect())
    }

    /// Published resources with server-side filters and pagination for the public catalogue.
    async fn resources_page(
        &self,
        ctx: &Context<'_>,
        grade_id: Option<ID>,
        subject_id: Option<ID>,
        academic_year: Option<i16>,
        school_term: Option<i16>,
        resource_type: Option<String>,
        search: Option<String>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<LearningResourcePage, ApiError> {
        let user_id = ctx.data_opt::<crate::auth::AuthUser>().map(|user| user.id);
        let filter = ResourceFilter {
            grade_id: grade_id.as_ref().map(parse_id).transpose()?,
            subject_id: subject_id.as_ref().map(parse_id).transpose()?,
            academic_year,
            school_term,
            resource_type: resource_type.filter(|value| !value.trim().is_empty()),
            search: search.map(|value| value.trim().to_string()).filter(|value| !value.is_empty()),
            is_published: Some(true),
        };
        let (limit, offset) = validation::page(limit, offset, 24, 60);
        let (items, total_count) = tokio::try_join!(
            services(ctx).resources.list(user_id, filter.clone(), limit, offset),
            services(ctx).resources.count(filter),
        )?;
        Ok(LearningResourcePage {
            items: items.into_iter().map(Into::into).collect(),
            total_count,
            limit: limit as i32,
            offset: offset as i32,
        })
    }

    async fn resource(&self, ctx: &Context<'_>, id: ID) -> Result<LearningResource, ApiError> {
        let user_id = ctx.data_opt::<crate::auth::AuthUser>().map(|user| user.id);
        Ok(services(ctx).resources.get_published(user_id, parse_id(&id)?).await?.into())
    }

    async fn resource_by_slug(&self, ctx: &Context<'_>, slug: String) -> Result<LearningResource, ApiError> {
        let user_id = ctx.data_opt::<crate::auth::AuthUser>().map(|user| user.id);
        Ok(services(ctx).resources.get_published_by_slug(user_id, &slug).await?.into())
    }

    /// Returns a short-lived signed URL for free resources or resources owned by the caller.
    async fn resource_download(&self, ctx: &Context<'_>, id: ID) -> Result<ResourceDownload, ApiError> {
        let user_id = ctx.data_opt::<crate::auth::AuthUser>().map(|user| user.id);
        Ok(services(ctx).resources.download(user_id, parse_id(&id)?).await?.into())
    }
}

#[derive(Default)]
pub struct QuizQuery;

#[Object]
impl QuizQuery {
    /// Published quizzes, optionally filtered. Paginated (default 50, max 100).
    async fn quizzes(
        &self,
        ctx: &Context<'_>,
        grade_id: Option<ID>,
        subject_id: Option<ID>,
        topic_id: Option<ID>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<Vec<Quiz>, ApiError> {
        let user = require_auth(ctx)?;
        let Some(profile) = services(ctx).users.learning_profile(user.id).await? else {
            return Ok(Vec::new());
        };
        let requested_grade = grade_id.as_ref().map(parse_id).transpose()?;
        if requested_grade.is_some_and(|id| id != profile.grade_id) {
            return Ok(Vec::new());
        }
        let requested_subject = subject_id.as_ref().map(parse_id).transpose()?;
        if requested_subject.is_some_and(|id| !profile.subject_ids.contains(&id)) {
            return Ok(Vec::new());
        }
        let filter = QuizFilter {
            grade_id: Some(profile.grade_id),
            subject_id: requested_subject,
            subject_ids: Some(profile.subject_ids),
            topic_id: topic_id.as_ref().map(parse_id).transpose()?,
            is_published: Some(true),
        };
        let (limit, offset) = validation::page(limit, offset, 50, 100);
        Ok(services(ctx).quizzes.list_published(user.id, filter, limit, offset).await?.into_iter().map(Into::into).collect())
    }

    /// A published quiz by id, or null if it does not exist / is not published.
    async fn quiz(&self, ctx: &Context<'_>, id: ID) -> Result<Option<Quiz>, ApiError> {
        let user = require_auth(ctx)?;
        match services(ctx).quizzes.get_unlocked(user.id, parse_id(&id)?).await {
            Ok(q) => Ok(Some(q.into())),
            Err(AppError::NotFound(_)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// One of the caller's own attempts (use it to resume a quiz).
    async fn quiz_attempt(&self, ctx: &Context<'_>, id: ID) -> Result<QuizAttempt, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).quizzes.get_attempt(user.id, parse_id(&id)?).await?.into())
    }

    /// The stored result of a submitted attempt, including the per-question review.
    async fn quiz_result(&self, ctx: &Context<'_>, attempt_id: ID) -> Result<QuizResult, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).quizzes.result(user.id, parse_id(&attempt_id)?).await?.into())
    }

    /// Stored coaching for one of the caller's attempts, or null if it was never requested.
    async fn quiz_coaching(&self, ctx: &Context<'_>, attempt_id: ID) -> Result<Option<QuizCoaching>, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).coaching.get(user.id, parse_id(&attempt_id)?).await?.map(Into::into))
    }

    /// How much of the quiz catalogue each of the caller's subjects has unlocked so far.
    async fn my_quiz_unlock(&self, ctx: &Context<'_>) -> Result<QuizUnlock, ApiError> {
        let user = require_auth(ctx)?;
        let (policy, rows) = services(ctx).quizzes.unlock_summary(user.id).await?;
        Ok(QuizUnlock::new(policy, rows))
    }

    /// The caller's latest state for every quiz they have started.
    async fn my_quiz_progress(&self, ctx: &Context<'_>) -> Result<Vec<QuizProgress>, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).quizzes.progress(user.id).await?.into_iter().map(Into::into).collect())
    }
}

#[derive(Default)]
pub struct LearningQuery;

#[Object]
impl LearningQuery {
    async fn my_dashboard(&self, ctx: &Context<'_>) -> Result<Dashboard, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).dashboard.dashboard(user.id).await?.into())
    }

    async fn my_mastery(&self, ctx: &Context<'_>) -> Result<Vec<Mastery>, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).dashboard.mastery(user.id).await?.into_iter().map(Into::into).collect())
    }
}

#[derive(Default)]
pub struct AdminQuery;

#[Object]
impl AdminQuery {
    /// [admin] Accounts that can sign in to the administration panel.
    async fn admin_administrators(&self, ctx: &Context<'_>) -> Result<Vec<Administrator>, ApiError> {
        require_admin(ctx)?;
        let rows = services(ctx).users.list_administrators().await?;
        Ok(rows
            .into_iter()
            .map(|(user, roles)| Administrator {
                id: ID(user.id.to_string()),
                email: user.email,
                display_name: user.display_name,
                first_name: user.first_name,
                last_name: user.last_name,
                roles,
                last_login_at: user.last_login_at,
                created_at: user.created_at,
            })
            .collect())
    }

    /// [admin] Learners with engagement and subscription summaries.
    async fn admin_students(
        &self,
        ctx: &Context<'_>,
        search: Option<String>,
        status: Option<String>,
        account_tier: Option<String>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<AdminStudentPage, ApiError> {
        require_admin(ctx)?;
        let (limit, offset) = validation::page(limit, offset, 20, 100);
        let search = search.as_deref().map(str::trim).filter(|v| !v.is_empty());
        let (items, total_count) =
            services(ctx).admin.students(search, status.as_deref(), account_tier.as_deref(), limit, offset).await?;
        Ok(AdminStudentPage {
            items: items.into_iter().map(Into::into).collect(),
            total_count,
            limit: limit as i32,
            offset: offset as i32,
        })
    }

    /// [admin] A complete learner overview excluding credentials and private provider payloads.
    async fn admin_student(&self, ctx: &Context<'_>, id: ID) -> Result<AdminStudentDetail, ApiError> {
        require_admin(ctx)?;
        let (student, subjects, attempts, mastery, payments) = services(ctx).admin.student(parse_id(&id)?).await?;
        Ok(AdminStudentDetail {
            student: student.into(),
            subjects: subjects.into_iter().map(Into::into).collect(),
            attempts: attempts.into_iter().map(Into::into).collect(),
            mastery: mastery.into_iter().map(Into::into).collect(),
            payments: payments.into_iter().map(Into::into).collect(),
        })
    }

    /// [admin] Payment ledger without access codes or provider response payloads.
    async fn admin_payments(
        &self,
        ctx: &Context<'_>,
        search: Option<String>,
        status: Option<String>,
        product_type: Option<String>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<AdminPaymentPage, ApiError> {
        require_admin(ctx)?;
        let (limit, offset) = validation::page(limit, offset, 20, 100);
        let search = search.as_deref().map(str::trim).filter(|v| !v.is_empty());
        let (items, total_count) =
            services(ctx).admin.payments(search, status.as_deref(), product_type.as_deref(), limit, offset).await?;
        Ok(AdminPaymentPage {
            items: items.into_iter().map(Into::into).collect(),
            total_count,
            limit: limit as i32,
            offset: offset as i32,
        })
    }

    /// [admin] Platform KPIs and a 30-day operating trend.
    async fn admin_dashboard(&self, ctx: &Context<'_>) -> Result<AdminDashboard, ApiError> {
        require_admin(ctx)?;
        let (metrics, daily) = services(ctx).admin.dashboard().await?;
        Ok(AdminDashboard { metrics: metrics.into(), daily: daily.into_iter().map(Into::into).collect() })
    }

    /// [admin] Paginated resources with a total count for scalable admin tables.
    async fn admin_resources_page(
        &self,
        ctx: &Context<'_>,
        grade_id: Option<ID>,
        subject_id: Option<ID>,
        is_published: Option<bool>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<LearningResourcePage, ApiError> {
        require_admin(ctx)?;
        let filter = ResourceFilter {
            grade_id: grade_id.as_ref().map(parse_id).transpose()?,
            subject_id: subject_id.as_ref().map(parse_id).transpose()?,
            academic_year: None,
            school_term: None,
            resource_type: None,
            search: None,
            is_published,
        };
        let (limit, offset) = validation::page(limit, offset, 20, 100);
        let (items, total_count) = tokio::try_join!(
            services(ctx).resources.list(None, filter.clone(), limit, offset),
            services(ctx).resources.count(filter),
        )?;
        Ok(LearningResourcePage {
            items: items.into_iter().map(Into::into).collect(),
            total_count,
            limit: limit as i32,
            offset: offset as i32,
        })
    }

    /// [admin] Published and draft resources. Private object keys remain hidden.
    async fn admin_resources(
        &self,
        ctx: &Context<'_>,
        grade_id: Option<ID>,
        subject_id: Option<ID>,
        is_published: Option<bool>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<Vec<LearningResource>, ApiError> {
        require_admin(ctx)?;
        let filter = ResourceFilter {
            grade_id: grade_id.as_ref().map(parse_id).transpose()?,
            subject_id: subject_id.as_ref().map(parse_id).transpose()?,
            academic_year: None,
            school_term: None,
            resource_type: None,
            search: None,
            is_published,
        };
        let (limit, offset) = validation::page(limit, offset, 50, 200);
        Ok(services(ctx).resources.list(None, filter, limit, offset).await?.into_iter().map(Into::into).collect())
    }
    /// [admin] Questions including the answer key. Paginated (default 50, max 200).
    async fn admin_questions(
        &self,
        ctx: &Context<'_>,
        concept_id: Option<ID>,
        is_published: Option<bool>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<Vec<AdminQuestion>, ApiError> {
        require_admin(ctx)?;
        let filter = QuestionFilter { concept_id: concept_id.as_ref().map(parse_id).transpose()?, is_published };
        let (limit, offset) = validation::page(limit, offset, 50, 200);
        Ok(services(ctx).questions.list(filter, limit, offset).await?.into_iter().map(Into::into).collect())
    }

    /// [admin] Paginated questions with a total count for scalable admin tables.
    async fn admin_questions_page(
        &self,
        ctx: &Context<'_>,
        concept_id: Option<ID>,
        is_published: Option<bool>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<AdminQuestionPage, ApiError> {
        require_admin(ctx)?;
        let filter = QuestionFilter { concept_id: concept_id.as_ref().map(parse_id).transpose()?, is_published };
        let (limit, offset) = validation::page(limit, offset, 20, 100);
        let (items, total_count) = tokio::try_join!(
            services(ctx).questions.list(filter.clone(), limit, offset),
            services(ctx).questions.count(filter),
        )?;
        Ok(AdminQuestionPage {
            items: items.into_iter().map(Into::into).collect(),
            total_count,
            limit: limit as i32,
            offset: offset as i32,
        })
    }

    /// [admin] One question including the answer key.
    async fn admin_question(&self, ctx: &Context<'_>, id: ID) -> Result<AdminQuestion, ApiError> {
        require_admin(ctx)?;
        Ok(services(ctx).questions.get(parse_id(&id)?).await?.into())
    }

    /// [admin] All quizzes, published or not.
    #[allow(clippy::too_many_arguments)]
    async fn admin_quizzes(
        &self,
        ctx: &Context<'_>,
        grade_id: Option<ID>,
        subject_id: Option<ID>,
        topic_id: Option<ID>,
        is_published: Option<bool>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<Vec<Quiz>, ApiError> {
        require_admin(ctx)?;
        let filter = QuizFilter {
            grade_id: grade_id.as_ref().map(parse_id).transpose()?,
            subject_id: subject_id.as_ref().map(parse_id).transpose()?,
            subject_ids: None,
            topic_id: topic_id.as_ref().map(parse_id).transpose()?,
            is_published,
        };
        let (limit, offset) = validation::page(limit, offset, 50, 200);
        Ok(services(ctx).quizzes.list_admin(filter, limit, offset).await?.into_iter().map(Into::into).collect())
    }

    /// [admin] Paginated quizzes with a total count for scalable admin tables.
    #[allow(clippy::too_many_arguments)]
    async fn admin_quizzes_page(
        &self,
        ctx: &Context<'_>,
        grade_id: Option<ID>,
        subject_id: Option<ID>,
        topic_id: Option<ID>,
        is_published: Option<bool>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<QuizPage, ApiError> {
        require_admin(ctx)?;
        let filter = QuizFilter {
            grade_id: grade_id.as_ref().map(parse_id).transpose()?,
            subject_id: subject_id.as_ref().map(parse_id).transpose()?,
            subject_ids: None,
            topic_id: topic_id.as_ref().map(parse_id).transpose()?,
            is_published,
        };
        let (limit, offset) = validation::page(limit, offset, 20, 100);
        let (items, total_count) = tokio::try_join!(
            services(ctx).quizzes.list_admin(filter.clone(), limit, offset),
            services(ctx).quizzes.count_admin(filter),
        )?;
        Ok(QuizPage {
            items: items.into_iter().map(Into::into).collect(),
            total_count,
            limit: limit as i32,
            offset: offset as i32,
        })
    }
    /// [admin] AI-generated quiz drafts awaiting (or past) review, newest first.
    async fn admin_quiz_drafts(
        &self,
        ctx: &Context<'_>,
        status: Option<DraftStatus>,
        grade_id: Option<ID>,
        subject_id: Option<ID>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<QuizDraftPage, ApiError> {
        require_admin(ctx)?;
        let filter = DraftFilter {
            status,
            grade_id: grade_id.as_ref().map(parse_id).transpose()?,
            subject_id: subject_id.as_ref().map(parse_id).transpose()?,
        };
        let (limit, offset) = validation::page(limit, offset, 20, 100);
        let (items, total_count) = tokio::try_join!(
            services(ctx).drafts.list(filter.clone(), limit, offset),
            services(ctx).drafts.count(filter),
        )?;
        Ok(QuizDraftPage {
            items: items.into_iter().map(Into::into).collect(),
            total_count,
            limit: limit as i32,
            offset: offset as i32,
        })
    }

    /// [admin] Is the AI service up, and what is it doing?
    async fn admin_forge_status(&self, ctx: &Context<'_>) -> Result<ForgeStatus, ApiError> {
        require_admin(ctx)?;
        Ok(services(ctx).forge.status().await?.into())
    }

    /// [admin] AI service jobs, newest first. `status`: queued, running, succeeded, failed or cancelled.
    async fn admin_forge_jobs(
        &self,
        ctx: &Context<'_>,
        status: Option<String>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<ForgeJobPage, ApiError> {
        require_admin(ctx)?;
        let (limit, offset) = validation::page(limit, offset, 20, 100);
        let (items, total_count) = services(ctx).forge.list(status.as_deref(), limit, offset).await?;
        Ok(ForgeJobPage {
            items: items.into_iter().map(Into::into).collect(),
            total_count,
            limit: limit as i32,
            offset: offset as i32,
        })
    }

    /// [admin] Helper Markdown notes for the AI service. These never appear in the learner shop.
    async fn admin_forge_documents(
        &self,
        ctx: &Context<'_>,
        limit: Option<i32>,
        offset: Option<i32>,
    ) -> Result<ForgeDocumentPage, ApiError> {
        require_admin(ctx)?;
        let (limit, offset) = validation::page(limit, offset, 20, 100);
        let (items, total_count) = services(ctx).forge.list_documents(limit, offset).await?;
        Ok(ForgeDocumentPage {
            items: items.into_iter().map(Into::into).collect(),
            total_count,
            limit: limit as i32,
            offset: offset as i32,
        })
    }

    /// [admin] One draft with its questions (including the answer key), checks, sources and audit trail.
    async fn admin_quiz_draft(&self, ctx: &Context<'_>, id: ID) -> Result<QuizDraftDetail, ApiError> {
        require_admin(ctx)?;
        Ok(services(ctx).drafts.detail(parse_id(&id)?).await?.into())
    }
}

//! Mutation resolvers, split by concern and merged into one root.

use async_graphql::{Context, MergedObject, Object, ID};

use super::{inputs::*, parse_id, services, types::*};
use crate::{
    auth::{require_admin, require_auth},
    error::ApiError,
    quiz::model::AnswerCmd,
};

#[derive(MergedObject, Default)]
pub struct MutationRoot(AuthMutation, QuizMutation, AdminMutation);

#[derive(Default)]
pub struct AuthMutation;

#[Object]
impl AuthMutation {
    async fn register(&self, ctx: &Context<'_>, input: RegisterInput) -> Result<AuthPayload, ApiError> {
        Ok(services(ctx).users.register(input.into()).await?.into())
    }

    async fn login(&self, ctx: &Context<'_>, input: LoginInput) -> Result<AuthPayload, ApiError> {
        Ok(services(ctx).users.login(&input.email, &input.password).await?.into())
    }

    /// Validate administrator credentials and email a short-lived, single-use OTP.
    async fn admin_login(&self, ctx: &Context<'_>, input: LoginInput) -> Result<AdminOtpChallenge, ApiError> {
        let metadata = ctx.data_unchecked::<crate::auth::RequestMetadata>().clone();
        Ok(services(ctx).users.begin_admin_login(&input.email, &input.password, metadata).await?.into())
    }

    /// Complete administrator MFA and issue session tokens only after OTP verification.
    async fn verify_admin_otp(
        &self,
        ctx: &Context<'_>,
        challenge_id: ID,
        code: String,
    ) -> Result<AuthPayload, ApiError> {
        Ok(services(ctx).users.verify_admin_otp(parse_id(&challenge_id)?, &code).await?.into())
    }

    /// Verify a Google Identity Services ID token and issue Orbit session tokens.
    async fn google_auth(&self, ctx: &Context<'_>, id_token: String) -> Result<AuthPayload, ApiError> {
        Ok(services(ctx).users.google_auth(&id_token).await?.into())
    }

    /// Exchange a refresh token for a new access + refresh token pair.
    async fn refresh_token(&self, ctx: &Context<'_>, refresh_token: String) -> Result<AuthPayload, ApiError> {
        Ok(services(ctx).users.refresh(&refresh_token).await?.into())
    }

    /// Tokens are stateless, so this only validates the caller; the client must discard its tokens.
    async fn logout(&self, ctx: &Context<'_>) -> Result<bool, ApiError> {
        require_auth(ctx)?;
        Ok(true)
    }

    /// Save the learner's curriculum scope after registration.
    async fn complete_onboarding(
        &self,
        ctx: &Context<'_>,
        input: CompleteOnboardingInput,
    ) -> Result<LearningProfile, ApiError> {
        let user = require_auth(ctx)?;
        let grade_id = parse_id(&input.grade_id)?;
        let subject_ids = input.subject_ids.iter().map(parse_id).collect::<Result<Vec<_>, _>>()?;
        Ok(services(ctx).users.complete_onboarding(user.id, input.username, grade_id, subject_ids).await?.into())
    }

    /// Create a KES 199 Paystack checkout for one month of Orbit Quiz Access.
    async fn initialize_premium_payment(&self, ctx: &Context<'_>) -> Result<PaymentCheckout, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).payments.initialize_premium(user.id).await?.into())
    }

    /// Create a monthly checkout for Quiz, Quiz + Grade Resources, or Premium Content.
    async fn initialize_subscription_payment(
        &self,
        ctx: &Context<'_>,
        plan: String,
    ) -> Result<PaymentCheckout, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).payments.initialize_subscription(user.id, &plan).await?.into())
    }

    /// Verify a Paystack transaction before unlocking one month of premium access.
    async fn verify_premium_payment(
        &self,
        ctx: &Context<'_>,
        reference: String,
    ) -> Result<PaymentConfirmation, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).payments.verify_premium(user.id, &reference).await?.into())
    }

    /// Create a Paystack checkout for one published learning resource.
    async fn initialize_resource_payment(
        &self,
        ctx: &Context<'_>,
        resource_id: ID,
        email: String,
    ) -> Result<PaymentCheckout, ApiError> {
        let user_id = ctx.data_opt::<crate::auth::AuthUser>().map(|user| user.id);
        Ok(services(ctx).payments.initialize_resource(user_id, &email, parse_id(&resource_id)?).await?.into())
    }

    /// Check whether this email already owns a resource, without starting another checkout.
    async fn resource_purchase_access(
        &self,
        ctx: &Context<'_>,
        resource_id: ID,
        email: String,
    ) -> Result<Option<ResourcePaymentConfirmation>, ApiError> {
        let resource_id = parse_id(&resource_id)?;
        let Some(mut confirmation) = services(ctx).payments.completed_resource_purchase(&email, resource_id).await?
        else {
            return Ok(None);
        };
        confirmation.download_url =
            Some(services(ctx).resources.download_purchase(&confirmation.reference, &email).await?.url);
        Ok(Some(confirmation.into()))
    }

    /// Verify payment and permanently grant the caller access to the resource.
    async fn verify_resource_payment(
        &self,
        ctx: &Context<'_>,
        reference: String,
        email: String,
    ) -> Result<ResourcePaymentConfirmation, ApiError> {
        let mut confirmation = services(ctx).payments.verify_resource(&reference, Some(&email)).await?;
        if confirmation.has_access {
            let download = services(ctx).resources.download_purchase(&reference, &email).await?;
            confirmation.download_url = Some(download.url.clone());
            let receipt = services(ctx).resources.purchase_receipt(&reference, &email).await?;
            let email_service = services(ctx).email.clone();
            let purchase_email = crate::email::ResourcePurchaseEmail {
                to: receipt.buyer_email,
                resource_title: receipt.resource_title,
                subject: receipt.subject,
                order_id: receipt.reference,
                purchase_date: receipt.paid_at.unwrap_or_else(chrono::Utc::now).to_rfc3339(),
                link_expiry: download.expires_at.to_rfc3339(),
                payment_method: receipt.payment_method.unwrap_or_else(|| "Paystack".into()),
                amount_paid: format_amount(receipt.amount, &receipt.currency),
                grade_level: receipt.grade_level,
                download_url: download.url,
            };
            tokio::spawn(async move {
                if let Err(error) = email_service.send_resource_purchase(&purchase_email).await {
                    tracing::warn!(%error, reference = %purchase_email.order_id, "resource purchase email could not be sent");
                }
            });
        }
        Ok(confirmation.into())
    }
}

fn format_amount(amount: i64, currency: &str) -> String {
    if amount % 100 == 0 {
        format!("{} {}", currency, amount / 100)
    } else {
        format!("{} {:.2}", currency, amount as f64 / 100.0)
    }
}

#[derive(Default)]
pub struct QuizMutation;

#[Object]
impl QuizMutation {
    /// Start a quiz, or resume the in-progress attempt for it.
    async fn start_quiz(&self, ctx: &Context<'_>, quiz_id: ID) -> Result<QuizAttempt, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).quizzes.start(user.id, parse_id(&quiz_id)?).await?.into())
    }

    /// Answer one question. Answers are final; the response reveals the correct option.
    async fn answer_question(
        &self,
        ctx: &Context<'_>,
        attempt_id: ID,
        question_id: ID,
        option_id: ID,
        time_spent_seconds: Option<i32>,
    ) -> Result<AnswerResult, ApiError> {
        let user = require_auth(ctx)?;
        let cmd = AnswerCmd {
            attempt_id: parse_id(&attempt_id)?,
            question_id: parse_id(&question_id)?,
            option_id: parse_id(&option_id)?,
            time_spent_seconds,
        };
        Ok(services(ctx).quizzes.answer(user.id, cmd).await?.into())
    }

    /// Skip a question and record it as an unanswered, zero-point response.
    async fn skip_question(
        &self,
        ctx: &Context<'_>,
        attempt_id: ID,
        question_id: ID,
    ) -> Result<AnswerResult, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).quizzes.skip(user.id, parse_id(&attempt_id)?, parse_id(&question_id)?).await?.into())
    }

    /// Score the attempt; award XP; update mastery and streak. Safe to call twice.
    async fn submit_quiz(&self, ctx: &Context<'_>, attempt_id: ID) -> Result<QuizResult, ApiError> {
        let user = require_auth(ctx)?;
        Ok(services(ctx).quizzes.submit(user.id, parse_id(&attempt_id)?).await?.into())
    }
}

#[derive(Default)]
pub struct AdminMutation;

#[Object]
impl AdminMutation {
    /// [admin] Create a short-lived, single-file S3 upload URL for resource documents.
    async fn create_resource_upload(
        &self,
        ctx: &Context<'_>,
        file_name: String,
        content_type: String,
        size_bytes: i64,
    ) -> Result<ResourceUpload, ApiError> {
        require_admin(ctx)?;
        Ok(services(ctx).resources.create_upload(&file_name, &content_type, size_bytes)?.into())
    }

    /// [admin] Create resource metadata. documentObjectKey is stored privately and never returned.
    async fn create_learning_resource(
        &self,
        ctx: &Context<'_>,
        input: CreateLearningResourceInput,
    ) -> Result<LearningResource, ApiError> {
        let admin = require_admin(ctx)?;
        let resource = services(ctx).resources.create(admin.id, input.into_cmd()?).await?;
        Ok(crate::resource::model::ResourceView { resource, has_access: false }.into())
    }

    /// [admin] Update resource metadata and optionally replace its private document.
    async fn update_learning_resource(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: UpdateLearningResourceInput,
    ) -> Result<LearningResource, ApiError> {
        require_admin(ctx)?;
        let resource = services(ctx).resources.update(parse_id(&id)?, input.into_cmd()?).await?;
        Ok(crate::resource::model::ResourceView { resource, has_access: false }.into())
    }

    /// [admin]
    async fn publish_learning_resource(&self, ctx: &Context<'_>, id: ID) -> Result<LearningResource, ApiError> {
        require_admin(ctx)?;
        let resource = services(ctx).resources.publish(parse_id(&id)?).await?;
        Ok(crate::resource::model::ResourceView { resource, has_access: false }.into())
    }

    /// [admin] Manual entitlement for support, complimentary access, or testing.
    async fn grant_learning_resource(&self, ctx: &Context<'_>, user_id: ID, resource_id: ID) -> Result<bool, ApiError> {
        require_admin(ctx)?;
        services(ctx).resources.grant(parse_id(&user_id)?, parse_id(&resource_id)?).await?;
        Ok(true)
    }
    /// [admin]
    async fn create_grade(&self, ctx: &Context<'_>, input: CreateGradeInput) -> Result<Grade, ApiError> {
        require_admin(ctx)?;
        Ok(services(ctx).curriculum.create_grade(input.into()).await?.into())
    }

    /// [admin]
    async fn create_subject(&self, ctx: &Context<'_>, input: CreateSubjectInput) -> Result<Subject, ApiError> {
        require_admin(ctx)?;
        Ok(services(ctx).curriculum.create_subject(input.into_cmd()?).await?.into())
    }

    /// [admin] Offer an existing subject in a grade.
    async fn assign_subject_to_grade(
        &self,
        ctx: &Context<'_>,
        grade_id: ID,
        subject_id: ID,
    ) -> Result<Subject, ApiError> {
        require_admin(ctx)?;
        Ok(services(ctx).curriculum.assign_subject_to_grade(parse_id(&grade_id)?, parse_id(&subject_id)?).await?.into())
    }

    /// [admin]
    async fn create_topic(&self, ctx: &Context<'_>, input: CreateTopicInput) -> Result<Topic, ApiError> {
        require_admin(ctx)?;
        Ok(services(ctx).curriculum.create_topic(input.into_cmd()?).await?.into())
    }

    /// [admin]
    async fn create_concept(&self, ctx: &Context<'_>, input: CreateConceptInput) -> Result<Concept, ApiError> {
        require_admin(ctx)?;
        Ok(services(ctx).curriculum.create_concept(input.into_cmd()?).await?.into())
    }

    /// [admin] Saved as a draft unless `publish: true`.
    async fn create_question(&self, ctx: &Context<'_>, input: CreateQuestionInput) -> Result<AdminQuestion, ApiError> {
        let admin = require_admin(ctx)?;
        Ok(services(ctx).questions.create(admin.id, input.into_cmd()?).await?.into())
    }

    /// [admin]
    async fn publish_question(&self, ctx: &Context<'_>, id: ID) -> Result<AdminQuestion, ApiError> {
        require_admin(ctx)?;
        Ok(services(ctx).questions.publish(parse_id(&id)?).await?.into())
    }

    /// [admin] Saved as a draft unless `publish: true` (then all questions must be published).
    async fn create_quiz(&self, ctx: &Context<'_>, input: CreateQuizInput) -> Result<Quiz, ApiError> {
        let admin = require_admin(ctx)?;
        Ok(services(ctx).quizzes.create(admin.id, input.into_cmd()?).await?.into())
    }

    /// [admin] Requires at least one question, all of them published.
    async fn publish_quiz(&self, ctx: &Context<'_>, id: ID) -> Result<Quiz, ApiError> {
        require_admin(ctx)?;
        Ok(services(ctx).quizzes.publish(parse_id(&id)?).await?.into())
    }
}

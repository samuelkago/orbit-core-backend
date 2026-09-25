//! Composition root for the application services. One instance is shared by all requests.

use sqlx::PgPool;

use crate::{
    admin::service::AdminService, auth::JwtService, config::Config, curriculum::service::CurriculumService,
    dashboard::DashboardService, email::EmailService, payment::service::PaymentService,
    question::service::QuestionService, quiz::service::QuizService, resource::service::ResourceService,
    storage::ObjectStorage, user::service::UserService,
};

#[derive(Clone)]
pub struct Services {
    pub admin: AdminService,
    pub users: UserService,
    pub curriculum: CurriculumService,
    pub questions: QuestionService,
    pub quizzes: QuizService,
    pub dashboard: DashboardService,
    pub payments: PaymentService,
    pub resources: ResourceService,
}

impl Services {
    pub fn new(pool: PgPool, jwt: JwtService, cfg: &Config) -> Self {
        let storage = ObjectStorage::new(
            cfg.s3_endpoint.clone(),
            cfg.s3_region.clone(),
            cfg.s3_bucket.clone(),
            cfg.s3_access_key.clone(),
            cfg.s3_secret_key.clone(),
            cfg.s3_force_path_style,
            cfg.s3_download_expiry_secs,
        );
        Self {
            admin: AdminService::new(pool.clone()),
            users: UserService::new(
                pool.clone(),
                jwt,
                cfg.google_client_id.clone(),
                EmailService::new(
                    cfg.ferry_api_base_url.clone(),
                    cfg.ferry_api_key.clone(),
                    cfg.ferry_from_email.clone(),
                ),
            ),
            curriculum: CurriculumService::new(pool.clone()),
            questions: QuestionService::new(pool.clone()),
            quizzes: QuizService::new(pool.clone(), cfg.free_quizzes_per_day),
            dashboard: DashboardService::new(pool.clone(), cfg.free_quizzes_per_day),
            payments: PaymentService::new(
                pool.clone(),
                cfg.paystack_secret_key.clone(),
                cfg.paystack_callback_url.clone(),
            ),
            resources: ResourceService::new(pool, storage),
        }
    }
}

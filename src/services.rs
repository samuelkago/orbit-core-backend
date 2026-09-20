//! Composition root for the application services. One instance is shared by all requests.

use sqlx::PgPool;

use crate::{
    auth::JwtService, config::Config, curriculum::service::CurriculumService, dashboard::DashboardService,
    payment::service::PaymentService, question::service::QuestionService, quiz::service::QuizService,
    user::service::UserService,
};

#[derive(Clone)]
pub struct Services {
    pub users: UserService,
    pub curriculum: CurriculumService,
    pub questions: QuestionService,
    pub quizzes: QuizService,
    pub dashboard: DashboardService,
    pub payments: PaymentService,
}

impl Services {
    pub fn new(pool: PgPool, jwt: JwtService, cfg: &Config) -> Self {
        Self {
            users: UserService::new(pool.clone(), jwt, cfg.google_client_id.clone()),
            curriculum: CurriculumService::new(pool.clone()),
            questions: QuestionService::new(pool.clone()),
            quizzes: QuizService::new(pool.clone(), cfg.free_quizzes_per_day),
            dashboard: DashboardService::new(pool.clone(), cfg.free_quizzes_per_day),
            payments: PaymentService::new(pool, cfg.paystack_secret_key.clone(), cfg.paystack_callback_url.clone()),
        }
    }
}

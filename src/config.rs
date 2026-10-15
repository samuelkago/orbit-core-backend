//! Application configuration, loaded once at startup from environment variables.
//! Fail fast: invalid or missing required settings abort startup with a clear message.

use std::{env, net::SocketAddr, str::FromStr};

use anyhow::{bail, Context, Result};

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub db_max_connections: u32,
    pub bind_addr: SocketAddr,

    pub jwt_secret: String,
    pub access_token_ttl_secs: i64,
    pub refresh_token_ttl_secs: i64,
    pub google_client_id: Option<String>,
    pub paystack_secret_key: Option<String>,
    pub paystack_callback_url: String,
    pub web_app_url: String,
    pub ferry_api_base_url: Option<String>,
    pub ferry_api_key: Option<String>,
    pub ferry_from_email: String,

    pub cors_allowed_origins: Vec<String>,

    pub enable_playground: bool,
    pub enable_introspection: bool,
    pub graphql_depth_limit: usize,
    pub graphql_complexity_limit: usize,

    /// Free-tier limit: quizzes a learner may *start* per UTC day.
    pub free_quizzes_per_day: i32,

    /// Optional: create/promote this admin account at startup.
    pub bootstrap_admin_email: Option<String>,
    pub bootstrap_admin_password: Option<String>,

    pub s3_endpoint: Option<String>,
    pub s3_region: String,
    pub s3_bucket: Option<String>,
    pub s3_access_key: Option<String>,
    pub s3_secret_key: Option<String>,
    pub s3_force_path_style: bool,
    pub s3_download_expiry_secs: i64,

    /// Shared secret the forge service presents (`X-Service-Key`) to post AI quiz drafts.
    /// When unset the internal ingest endpoint is disabled.
    pub forge_service_key: Option<String>,
    /// Base URL of the forge coaching service, e.g. `http://127.0.0.1:8090`.
    pub forge_coach_url: Option<String>,

    /// Progressive quiz catalogue: quizzes visible per subject before any completion...
    pub quiz_unlock_initial: i64,
    /// ...and how many more each completed quiz in that subject reveals.
    pub quiz_unlock_per_completion: i64,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let jwt_secret = required("JWT_SECRET")?;
        if jwt_secret.len() < 32 {
            bail!("JWT_SECRET must be at least 32 characters (try: openssl rand -hex 32)");
        }
        let ferry_api_base_url = optional("FERRY_API_BASE_URL");
        let ferry_api_key = optional("FERRY_API_KEY");
        if ferry_api_base_url.is_some() != ferry_api_key.is_some() {
            bail!("FERRY_API_BASE_URL and FERRY_API_KEY must be configured together");
        }

        Ok(Self {
            database_url: required("DATABASE_URL")?,
            db_max_connections: parsed("DB_MAX_CONNECTIONS", 10)?,
            bind_addr: parsed("BIND_ADDR", SocketAddr::from(([0, 0, 0, 0], 7777)))?,

            jwt_secret,
            access_token_ttl_secs: parsed("ACCESS_TOKEN_TTL_SECS", 15 * 60)?,
            refresh_token_ttl_secs: parsed("REFRESH_TOKEN_TTL_SECS", 30 * 24 * 60 * 60)?,
            google_client_id: optional("GOOGLE_CLIENT_ID"),
            paystack_secret_key: optional("PAYSTACK_SECRET_KEY"),
            paystack_callback_url: env::var("PAYSTACK_CALLBACK_URL")
                .unwrap_or_else(|_| "http://localhost:7777/payments/paystack/callback".to_string()),
            web_app_url: env::var("WEB_APP_URL").unwrap_or_else(|_| "http://localhost:3000".to_string()),
            ferry_api_base_url,
            ferry_api_key,
            ferry_from_email: env::var("FERRY_FROM_EMAIL").unwrap_or_else(|_| "orbit@avaberg.co.ke".to_string()),

            cors_allowed_origins: env::var("CORS_ALLOWED_ORIGINS")
                .unwrap_or_else(|_| "http://localhost:3000".to_string())
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),

            enable_playground: parsed("ENABLE_PLAYGROUND", true)?,
            enable_introspection: parsed("ENABLE_INTROSPECTION", true)?,
            graphql_depth_limit: parsed("GRAPHQL_DEPTH_LIMIT", 10)?,
            graphql_complexity_limit: parsed("GRAPHQL_COMPLEXITY_LIMIT", 300)?,

            free_quizzes_per_day: parsed("FREE_QUIZZES_PER_DAY", 5)?,

            bootstrap_admin_email: optional("BOOTSTRAP_ADMIN_EMAIL"),
            bootstrap_admin_password: optional("BOOTSTRAP_ADMIN_PASSWORD"),
            s3_endpoint: optional("S3_ENDPOINT"),
            s3_region: env::var("S3_REGION").unwrap_or_else(|_| "us-east-1".to_string()),
            s3_bucket: optional("S3_BUCKET"),
            s3_access_key: optional("S3_ACCESS_KEY"),
            s3_secret_key: optional("S3_SECRET_KEY"),
            s3_force_path_style: parsed("S3_FORCE_PATH_STYLE", true)?,
            s3_download_expiry_secs: parsed("S3_DOWNLOAD_EXPIRY_SECS", 300)?,

            forge_service_key: forge_service_key()?,
            forge_coach_url: optional("FORGE_COACH_URL").map(|u| u.trim_end_matches('/').to_string()),
            quiz_unlock_initial: parsed("QUIZ_UNLOCK_INITIAL", 3)?,
            quiz_unlock_per_completion: parsed("QUIZ_UNLOCK_PER_COMPLETION", 2)?,
        })
    }
}

fn forge_service_key() -> Result<Option<String>> {
    let key = optional("FORGE_SERVICE_KEY");
    if key.as_ref().is_some_and(|k| k.len() < 24) {
        bail!("FORGE_SERVICE_KEY must be at least 24 characters (try: openssl rand -hex 24)");
    }
    Ok(key)
}

fn required(key: &str) -> Result<String> {
    env::var(key).with_context(|| format!("missing required environment variable {key}"))
}

fn optional(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.trim().is_empty())
}

fn parsed<T>(key: &str, default: T) -> Result<T>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    match env::var(key) {
        Ok(v) if !v.trim().is_empty() => {
            v.trim().parse::<T>().with_context(|| format!("invalid value for {key}: {v:?}"))
        }
        _ => Ok(default),
    }
}

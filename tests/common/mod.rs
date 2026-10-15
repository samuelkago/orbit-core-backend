#![allow(dead_code)] // each test binary uses a different subset of these helpers

//! Shared helpers for integration tests.

use async_graphql::{Request, Variables};
use learnquest::{
    auth::{AuthUser, JwtService},
    config::Config,
    graphql::{build_schema, AppSchema},
    services::Services,
};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

pub const JWT_SECRET: &str = "integration-test-secret-integration-test-secret";

pub fn test_config(free_quizzes_per_day: i32) -> Config {
    Config {
        database_url: String::new(),
        db_max_connections: 5,
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        jwt_secret: JWT_SECRET.into(),
        access_token_ttl_secs: 900,
        refresh_token_ttl_secs: 3600,
        google_client_id: None,
        paystack_secret_key: None,
        paystack_callback_url: "http://localhost:7777/payments/paystack/callback".into(),
        web_app_url: "http://localhost:3000".into(),
        ferry_api_base_url: None,
        ferry_api_key: None,
        ferry_from_email: "orbit@example.test".into(),
        cors_allowed_origins: vec!["http://localhost:3000".into()],
        enable_playground: true,
        enable_introspection: true,
        graphql_depth_limit: 10,
        graphql_complexity_limit: 300,
        free_quizzes_per_day,
        bootstrap_admin_email: None,
        bootstrap_admin_password: None,
        s3_endpoint: None,
        s3_region: "us-east-1".into(),
        s3_bucket: None,
        s3_access_key: None,
        s3_secret_key: None,
        s3_force_path_style: true,
        s3_download_expiry_secs: 300,
        forge_service_key: Some("test-forge-service-key-0123456789".into()),
        forge_coach_url: None,
        quiz_unlock_initial: 3,
        quiz_unlock_per_completion: 2,
    }
}

pub fn jwt() -> JwtService {
    JwtService::new(JWT_SECRET, 900, 3600)
}

pub fn services(pool: &PgPool, cfg: &Config) -> Services {
    Services::new(pool.clone(), jwt(), cfg)
}

pub fn schema(pool: &PgPool, cfg: &Config) -> AppSchema {
    build_schema(services(pool, cfg), cfg)
}

/// Execute an operation and return the full JSON response (`data` + `errors`).
pub async fn exec(schema: &AppSchema, user: Option<&AuthUser>, query: &str, vars: Value) -> Value {
    let mut req = Request::new(query).variables(Variables::from_json(vars));
    if let Some(u) = user {
        req = req.data(u.clone());
    }
    serde_json::to_value(schema.execute(req).await).unwrap()
}

/// Assert there are no errors and return `data`.
pub fn ok(resp: &Value) -> &Value {
    assert!(resp["errors"].is_null(), "unexpected GraphQL errors: {resp:#}");
    &resp["data"]
}

pub fn err_code(resp: &Value) -> &str {
    resp["errors"][0]["extensions"]["code"].as_str().unwrap_or_else(|| panic!("expected an error, got: {resp:#}"))
}

pub fn id(v: &Value) -> String {
    v.as_str().expect("id string").to_string()
}

pub fn auth_from_payload(payload: &Value) -> AuthUser {
    AuthUser {
        id: Uuid::parse_str(payload["user"]["id"].as_str().unwrap()).unwrap(),
        roles: payload["user"]["roles"].as_array().unwrap().iter().map(|r| r.as_str().unwrap().to_string()).collect(),
    }
}

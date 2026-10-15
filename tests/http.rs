//! HTTP-level checks: bearer-token authentication, health probes, request limits.

mod common;

use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
};
use common::*;
use learnquest::http::{router, AppState};
use learnquest::payment::service::PaymentService;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

fn app(pool: PgPool) -> axum::Router {
    let cfg = test_config(5);
    let payments = PaymentService::new(pool.clone(), None, cfg.paystack_callback_url.clone());
    let state = AppState {
        schema: schema(&pool, &cfg),
        pool: pool.clone(),
        jwt: jwt(),
        payments,
        drafts: learnquest::draft::service::DraftService::new(pool.clone()),
        forge: learnquest::forge::service::ForgeService::new(
            pool.clone(),
            learnquest::storage::ObjectStorage::new(None, "us-east-1".into(), None, None, None, true, 300),
        ),
        forge_service_key: cfg.forge_service_key.clone(),
        enable_playground: false,
        web_app_url: cfg.web_app_url.clone(),
    };
    router(state, &cfg)
}

async fn post(app: &axum::Router, token: Option<&str>, query: &str) -> (StatusCode, Value) {
    let mut req = Request::post("/graphql").header(header::CONTENT_TYPE, "application/json");
    if let Some(t) = token {
        req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let resp = app.clone().oneshot(req.body(Body::from(json!({"query": query}).to_string())).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[sqlx::test(migrations = "./migrations")]
async fn bearer_auth_and_probes(pool: PgPool) {
    let app = app(pool);

    let (status, body) = post(
        &app,
        None,
        "mutation { register(input:{email:\"h@example.com\", password:\"password-123\"}) { accessToken } }",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let token = body["data"]["register"]["accessToken"].as_str().unwrap().to_string();

    // authenticated
    let (_, body) = post(&app, Some(&token), "{ me { email } }").await;
    assert_eq!(body["data"]["me"]["email"], "h@example.com");

    // anonymous and garbage tokens are treated as anonymous, not HTTP errors
    let (status, body) = post(&app, None, "{ me { email } }").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["data"]["me"].is_null());
    let (status, body) = post(&app, Some("garbage"), "{ me { email } }").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["data"]["me"].is_null());

    // protected operation with a stale/invalid token -> GraphQL UNAUTHENTICATED
    let (_, body) = post(&app, Some("garbage"), "{ myDashboard { level { level } } }").await;
    assert_eq!(body["errors"][0]["extensions"]["code"], "UNAUTHENTICATED");

    // depth limit protects against abusive queries (limit is 10 in test config)
    let deep =
        format!("{{ __schema {{ types {{ fields {{ type {}name {} }} }} }} }}", "{ ofType ".repeat(9), "}".repeat(9));
    let (_, body) = post(&app, Some(&token), &deep).await;
    let msg = body["errors"][0]["message"].as_str().unwrap_or_default().to_lowercase();
    assert!(msg.contains("deep"), "expected depth-limit error, got: {body}");

    // probes
    for (path, expect) in [("/health", "ok"), ("/ready", "ready")] {
        let resp = app.clone().oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "{path}");
        let v: Value = serde_json::from_slice(&to_bytes(resp.into_body(), usize::MAX).await.unwrap()).unwrap();
        assert_eq!(v["status"], expect);
    }

    // playground disabled -> 404
    let resp = app.clone().oneshot(Request::get("/graphql").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

//! AI service queue: admin enqueues, the worker claims over HTTP, reports progress and metrics.

mod common;

use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
};
use common::*;
use learnquest::{auth::AuthUser, graphql::AppSchema, http::{router, AppState}, payment::service::PaymentService};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

const KEY: &str = "test-forge-service-key-0123456789";

fn app(pool: &PgPool) -> axum::Router {
    let mut cfg = test_config(5);
    cfg.forge_service_key = Some(KEY.into());
    let state = AppState {
        schema: schema(pool, &cfg),
        pool: pool.clone(),
        jwt: jwt(),
        payments: PaymentService::new(pool.clone(), None, cfg.paystack_callback_url.clone()),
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

async fn call(app: &axum::Router, path: &str, key: Option<&str>, body: Value) -> (StatusCode, Value) {
    let mut req = Request::post(path).header(header::CONTENT_TYPE, "application/json");
    if let Some(k) = key {
        req = req.header("x-service-key", k);
    }
    let resp = app.clone().oneshot(req.body(Body::from(body.to_string())).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn login_admin(pool: &PgPool, schema: &AppSchema) -> AuthUser {
    services(pool, &test_config(5)).users.bootstrap_admin("admin@example.com", "admin-password-1").await.unwrap();
    let r = exec(
        schema,
        None,
        "mutation { login(input:{email:\"admin@example.com\", password:\"admin-password-1\"}) { user { id roles } } }",
        json!({}),
    )
    .await;
    auth_from_payload(&ok(&r)["login"])
}

const ENQUEUE: &str = "mutation($k: ForgeJobKind!, $p: JSON!) { adminEnqueueForgeJob(kind: $k, params: $p) { id kind status params } }";

#[sqlx::test]
async fn admins_queue_and_cancel_jobs(pool: PgPool) {
    let cfg = test_config(5);
    let schema = schema(&pool, &cfg);
    let admin = login_admin(&pool, &schema).await;

    let reg = exec(&schema, None, "mutation($i: RegisterInput!){ register(input:$i){ user { id roles } } }",
        json!({"i": {"email": "sam@example.com", "password": "password-123"}})).await;
    let sam = auth_from_payload(&ok(&reg)["register"]);
    let denied = exec(&schema, Some(&sam), ENQUEUE, json!({"k": "GENERATE", "p": {"query": "Grade 6 Maths"}})).await;
    assert_eq!(err_code(&denied), "FORBIDDEN");

    let bad = exec(&schema, Some(&admin), ENQUEUE, json!({"k": "GENERATE", "p": {"query": "x"}})).await;
    assert_eq!(err_code(&bad), "BAD_USER_INPUT");

    let job = exec(&schema, Some(&admin), ENQUEUE, json!({"k": "GENERATE", "p": {"query": "Grade 6 Maths - Fractions", "count": 4, "grade_code": "g6"}})).await;
    let job = &ok(&job)["adminEnqueueForgeJob"];
    assert_eq!(job["status"], "queued");
    assert_eq!(job["params"]["grade_code"], "G6");
    assert_eq!(job["params"]["difficulty"], "medium");

    // Only one ingest at a time.
    ok(&exec(&schema, Some(&admin), ENQUEUE, json!({"k": "INGEST", "p": {}})).await);
    let again = exec(&schema, Some(&admin), ENQUEUE, json!({"k": "INGEST", "p": {}})).await;
    assert_eq!(err_code(&again), "CONFLICT");

    let status = exec(&schema, Some(&admin), "{ adminForgeStatus { online queuedJobs runningJobs } }", json!({})).await;
    assert_eq!(ok(&status)["adminForgeStatus"], json!({"online": false, "queuedJobs": 2, "runningJobs": 0}));

    // A queued job is cancelled at once; a finished one cannot be cancelled again.
    let cancelled = exec(&schema, Some(&admin), "mutation($i: ID!){ adminCancelForgeJob(id: $i){ status } }", json!({"i": job["id"]})).await;
    assert_eq!(ok(&cancelled)["adminCancelForgeJob"]["status"], "cancelled");
    let twice = exec(&schema, Some(&admin), "mutation($i: ID!){ adminCancelForgeJob(id: $i){ status } }", json!({"i": job["id"]})).await;
    assert_eq!(err_code(&twice), "CONFLICT");

    let list = exec(&schema, Some(&admin), "{ adminForgeJobs(status: \"queued\") { totalCount items { kind } } }", json!({})).await;
    assert_eq!(ok(&list)["adminForgeJobs"]["totalCount"], 1);
}

#[sqlx::test]
async fn worker_lifecycle_over_http(pool: PgPool) {
    let cfg = test_config(5);
    let schema = schema(&pool, &cfg);
    let admin = login_admin(&pool, &schema).await;
    let app = app(&pool);
    let me = json!({"worker_id": "forge-1"});

    // The machine API is closed to anyone without the shared secret.
    assert_eq!(call(&app, "/internal/forge/jobs/claim", None, me.clone()).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(&app, "/internal/forge/jobs/claim", Some("wrong"), me.clone()).await.0, StatusCode::UNAUTHORIZED);

    // Idle queue.
    assert_eq!(call(&app, "/internal/forge/jobs/claim", Some(KEY), me.clone()).await.0, StatusCode::NO_CONTENT);

    // Heartbeat makes the worker visible, with its metrics.
    let hb = json!({"worker_id": "forge-1", "version": "1.0", "metrics": {"ollama": {"ok": true, "tokens_per_second": 4.5}}});
    assert_eq!(call(&app, "/internal/forge/heartbeat", Some(KEY), hb).await.0, StatusCode::NO_CONTENT);
    let status = exec(&schema, Some(&admin), "{ adminForgeStatus { online workerId version metrics } }", json!({})).await;
    let s = &ok(&status)["adminForgeStatus"];
    assert_eq!((&s["online"], &s["workerId"]), (&json!(true), &json!("forge-1")));
    assert_eq!(s["metrics"]["ollama"]["tokens_per_second"], 4.5);

    // Enqueue, claim exactly once.
    let job = exec(&schema, Some(&admin), ENQUEUE, json!({"k": "GENERATE", "p": {"query": "Grade 6 Maths - Fractions"}})).await;
    let job_id = id(&ok(&job)["adminEnqueueForgeJob"]["id"]);
    let (st, claimed) = call(&app, "/internal/forge/jobs/claim", Some(KEY), me.clone()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!((&claimed["id"], &claimed["kind"]), (&json!(job_id), &json!("generate")));
    assert_eq!(call(&app, "/internal/forge/jobs/claim", Some(KEY), json!({"worker_id": "forge-2"})).await.0, StatusCode::NO_CONTENT);

    // Progress; an admin's cancel request is relayed in the reply.
    let progress = json!({"worker_id": "forge-1", "done": 2, "total": 6, "message": "batch 1/3"});
    let path = format!("/internal/forge/jobs/{job_id}/progress");
    let (_, reply) = call(&app, &path, Some(KEY), progress.clone()).await;
    assert_eq!(reply["cancel"], false);
    // Another worker cannot touch someone else's job.
    assert_eq!(call(&app, &path, Some(KEY), json!({"worker_id": "forge-2", "done": 1, "total": 6})).await.0, StatusCode::NOT_FOUND);
    exec(&schema, Some(&admin), "mutation($i: ID!){ adminCancelForgeJob(id: $i){ cancelRequested status } }", json!({"i": job_id})).await;
    let (_, reply) = call(&app, &path, Some(KEY), progress).await;
    assert_eq!(reply["cancel"], true);

    // Finish.
    let finish = json!({"worker_id": "forge-1", "status": "cancelled", "result": {"drafts": 0}});
    assert_eq!(call(&app, &format!("/internal/forge/jobs/{job_id}/finish"), Some(KEY), finish).await.0, StatusCode::NO_CONTENT);
    let list = exec(&schema, Some(&admin), "{ adminForgeJobs { items { status progressDone progressTotal message result } } }", json!({})).await;
    let item = &ok(&list)["adminForgeJobs"]["items"][0];
    assert_eq!(item["status"], "cancelled");
    assert_eq!((&item["progressDone"], &item["progressTotal"]), (&json!(2), &json!(6)));
    assert_eq!(item["message"], "batch 1/3");
}

#[sqlx::test]
async fn jobs_of_a_silent_worker_are_failed(pool: PgPool) {
    let cfg = test_config(5);
    let schema = schema(&pool, &cfg);
    let admin = login_admin(&pool, &schema).await;
    let app = app(&pool);

    let job = exec(&schema, Some(&admin), ENQUEUE, json!({"k": "INGEST", "p": {}})).await;
    let job_id = id(&ok(&job)["adminEnqueueForgeJob"]["id"]);
    call(&app, "/internal/forge/jobs/claim", Some(KEY), json!({"worker_id": "forge-1"})).await;
    sqlx::query("UPDATE forge_jobs SET heartbeat_at = NOW() - INTERVAL '1 hour'").execute(&pool).await.unwrap();

    // The next claim sweeps the dead job so it never blocks the queue.
    call(&app, "/internal/forge/jobs/claim", Some(KEY), json!({"worker_id": "forge-1"})).await;
    let list = exec(&schema, Some(&admin), "{ adminForgeJobs { items { id status error } } }", json!({})).await;
    let item = &ok(&list)["adminForgeJobs"]["items"][0];
    assert_eq!((&item["id"], &item["status"]), (&json!(job_id), &json!("failed")));
    assert!(item["error"].as_str().unwrap().contains("stopped responding"));
}

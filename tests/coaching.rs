//! Personalised quiz coaching: instant rule-based feedback, optionally upgraded by the AI service.

mod common;

use std::time::Duration;

use axum::{routing::post, Json, Router};
use common::*;
use learnquest::{auth::AuthUser, draft::model::IngestDraft, graphql::AppSchema};
use serde_json::{json, Value};
use sqlx::PgPool;

fn draft() -> IngestDraft {
    serde_json::from_value(json!({
        "grade_code": "G4", "subject_code": "MATH", "strand": "Numbers", "sub_strand": "Fractions",
        "title": "Fraction Fun", "difficulty": "easy",
        "questions": [
            {"question_text": "What is 1/2 + 1/2?", "options": ["1", "2", "1/4", "0"], "correct_index": 0,
             "explanation": "Two halves make a whole.", "concept": "Adding fractions"},
            {"question_text": "How many quarters make a whole?", "options": ["2", "3", "4", "8"], "correct_index": 2,
             "concept": "Counting parts"}
        ]
    }))
    .unwrap()
}

/// Admin approves one draft; a learner submits an attempt without answering. Returns (learner, attempt id).
async fn finished_attempt(pool: &PgPool, cfg: &learnquest::config::Config, schema: &AppSchema) -> (AuthUser, String) {
    let svc = services(pool, cfg);
    svc.users.bootstrap_admin("admin@example.com", "admin-password-1").await.unwrap();
    let login = exec(
        schema,
        None,
        "mutation { login(input:{email:\"admin@example.com\", password:\"admin-password-1\"}) { user { id roles } } }",
        json!({}),
    )
    .await;
    let admin = auth_from_payload(&ok(&login)["login"]);
    let created = svc.drafts.ingest(draft()).await.unwrap();
    let r = exec(
        schema,
        Some(&admin),
        "mutation($id: ID!){ reviewQuizDraft(draftId:$id, action: APPROVE){ draft { publishedQuizId } } }",
        json!({"id": created.draft_id.to_string()}),
    )
    .await;
    let quiz_id = ok(&r)["reviewQuizDraft"]["draft"]["publishedQuizId"].clone();

    let reg = exec(
        schema,
        None,
        "mutation($i: RegisterInput!){ register(input:$i){ user { id roles } } }",
        json!({"i": {"email": "sam@example.com", "password": "password-123"}}),
    )
    .await;
    let sam = auth_from_payload(&ok(&reg)["register"]);
    let grades = exec(schema, Some(&admin), "{ grades { id code } }", json!({})).await;
    let g4 = ok(&grades)["grades"].as_array().unwrap().iter().find(|g| g["code"] == "G4").unwrap()["id"].clone();
    let subjects = exec(schema, Some(&admin), "query($g: ID!){ subjects(gradeId:$g){ id code } }", json!({"g": g4})).await;
    let math = ok(&subjects)["subjects"].as_array().unwrap().iter().find(|s| s["code"] == "MATH").unwrap()["id"].clone();
    exec(
        schema,
        Some(&sam),
        "mutation($i: CompleteOnboardingInput!){ completeOnboarding(input:$i){ onboardingCompleted } }",
        json!({"i": {"gradeId": g4, "subjectIds": [math]}}),
    )
    .await;

    let start = exec(schema, Some(&sam), "mutation($q: ID!){ startQuiz(quizId:$q){ id } }", json!({"q": quiz_id})).await;
    let attempt = ok(&start)["startQuiz"]["id"].clone();
    exec(schema, Some(&sam), "mutation($a: ID!){ submitQuiz(attemptId:$a){ passed } }", json!({"a": attempt})).await;
    (sam, id(&attempt))
}

const REQUEST: &str = r#"mutation($a: ID!){ requestQuizCoaching(attemptId:$a){ source aiStatus headline focusAreas tips nextStep } }"#;

#[sqlx::test]
async fn rule_based_coaching_is_instant_and_private(pool: PgPool) {
    let cfg = test_config(5);
    let schema = schema(&pool, &cfg);
    let (sam, attempt) = finished_attempt(&pool, &cfg, &schema).await;

    let first = exec(&schema, Some(&sam), REQUEST, json!({"a": attempt})).await;
    let c = &ok(&first)["requestQuizCoaching"];
    assert_eq!(c["source"], "rules");
    assert_eq!(c["aiStatus"], "none", "no AI service configured");
    assert!(!c["focusAreas"].as_array().unwrap().is_empty(), "skipping everything leaves focus areas");
    assert!(c["nextStep"].as_str().unwrap().contains("50%"));

    // Idempotent, and readable through the query.
    let again = exec(&schema, Some(&sam), "query($a: ID!){ quizCoaching(attemptId:$a){ headline } }", json!({"a": attempt})).await;
    assert_eq!(ok(&again)["quizCoaching"]["headline"], c["headline"]);

    // Another learner cannot read or request it.
    let other = exec(&schema, None, "mutation($i: RegisterInput!){ register(input:$i){ user { id roles } } }",
        json!({"i": {"email": "eve@example.com", "password": "password-123"}})).await;
    let eve = auth_from_payload(&ok(&other)["register"]);
    let peek = exec(&schema, Some(&eve), "query($a: ID!){ quizCoaching(attemptId:$a){ headline } }", json!({"a": attempt})).await;
    assert!(ok(&peek)["quizCoaching"].is_null());
    let steal = exec(&schema, Some(&eve), REQUEST, json!({"a": attempt})).await;
    assert_eq!(err_code(&steal), "NOT_FOUND");
}

#[sqlx::test]
async fn ai_coaching_upgrades_in_the_background(pool: PgPool) {
    // A stand-in for the forge /coach endpoint.
    let app = Router::new().route(
        "/coach",
        post(|Json(facts): Json<Value>| async move {
            assert_eq!(facts["quiz_title"], "Fraction Fun");
            Json(json!({
                "headline": "Nice try, Sam!", "strengths": [], "focus_areas": ["Adding fractions"],
                "tips": ["Picture two halves joining."], "next_step": "Retake the quiz.", "model": "test-model"
            }))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let mut cfg = test_config(5);
    cfg.forge_coach_url = Some(url);
    let schema = schema(&pool, &cfg);
    let (sam, attempt) = finished_attempt(&pool, &cfg, &schema).await;

    let first = exec(&schema, Some(&sam), REQUEST, json!({"a": attempt})).await;
    assert_eq!(ok(&first)["requestQuizCoaching"]["source"], "rules", "the learner never waits for the model");

    let mut upgraded = Value::Null;
    for _ in 0..50 {
        let r = exec(&schema, Some(&sam), "query($a: ID!){ quizCoaching(attemptId:$a){ source aiStatus headline } }", json!({"a": attempt})).await;
        let c = ok(&r)["quizCoaching"].clone();
        if c["source"] == "ai" {
            upgraded = c;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(upgraded["headline"], "Nice try, Sam!", "coaching should be upgraded: {upgraded:#}");
    assert_eq!(upgraded["aiStatus"], "ready");
}

#[sqlx::test]
async fn a_dead_ai_service_leaves_rule_based_coaching(pool: PgPool) {
    let mut cfg = test_config(5);
    cfg.forge_coach_url = Some("http://127.0.0.1:1".into());
    let schema = schema(&pool, &cfg);
    let (sam, attempt) = finished_attempt(&pool, &cfg, &schema).await;
    exec(&schema, Some(&sam), REQUEST, json!({"a": attempt})).await;

    for _ in 0..50 {
        let r = exec(&schema, Some(&sam), "query($a: ID!){ quizCoaching(attemptId:$a){ source aiStatus } }", json!({"a": attempt})).await;
        let c = &ok(&r)["quizCoaching"];
        if c["aiStatus"] == "failed" {
            assert_eq!(c["source"], "rules");
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("aiStatus never became failed");
}

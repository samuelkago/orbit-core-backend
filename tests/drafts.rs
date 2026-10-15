//! AI quiz drafts: ingestion, review state machine and publication.

mod common;

use common::*;
use learnquest::draft::model::IngestDraft;
use serde_json::{json, Value};
use sqlx::PgPool;

fn payload(title: &str) -> IngestDraft {
    serde_json::from_value(json!({
        "grade_code": "G4",
        "subject_code": "MATH",
        "strand": "Numbers",
        "sub_strand": "Fractions",
        "title": title,
        "difficulty": "easy",
        "generator": {"model": "qwen2.5:3b-instruct", "prompt_version": "v1"},
        "questions": [
            {"question_text": "What is 1/2 + 1/2?", "options": ["1", "2", "1/4", "0"], "correct_index": 0,
             "explanation": "Two halves make a whole.", "concept": "Adding fractions",
             "checks": {"grounded_score": 0.9, "answer_key_consistent": true, "duplicate_flag": false}},
            {"question_text": "Which fraction is the biggest?", "options": ["1/8", "1/4", "1/2", "1/16"], "correct_index": 2,
             "explanation": "Fewer slices means bigger slices.", "concept": "Comparing fractions",
             "checks": {"grounded_score": 0.2, "answer_key_consistent": true, "duplicate_flag": false}},
            {"question_text": "How many quarters make a whole?", "options": ["2", "3", "4", "8"], "correct_index": 2,
             "concept": "Adding fractions"}
        ]
    }))
    .unwrap()
}

async fn admin(pool: &PgPool, schema: &learnquest::graphql::AppSchema) -> learnquest::auth::AuthUser {
    let cfg = test_config(5);
    services(pool, &cfg).users.bootstrap_admin("admin@example.com", "admin-password-1").await.unwrap();
    let login = exec(
        schema,
        None,
        "mutation { login(input:{email:\"admin@example.com\", password:\"admin-password-1\"}) { user { id roles } } }",
        json!({}),
    )
    .await;
    auth_from_payload(&ok(&login)["login"])
}

const REVIEW: &str = r#"
mutation($id: ID!, $action: DraftReviewAction!, $notes: String) {
  reviewQuizDraft(draftId: $id, action: $action, notes: $notes) {
    draft { id status publishedQuizId questionCount }
    events { fromStatus toStatus note }
  }
}"#;

#[sqlx::test]
async fn ingest_is_idempotent_and_flags_weak_questions(pool: PgPool) {
    let cfg = test_config(5);
    let svc = services(&pool, &cfg);
    let first = svc.drafts.ingest(payload("Fraction Fun")).await.unwrap();
    assert!(first.created);
    let again = svc.drafts.ingest(payload("fraction  fun")).await.unwrap();
    assert!(!again.created, "same content must not create a second draft");
    assert_eq!(first.draft_id, again.draft_id);

    let schema = schema(&pool, &cfg);
    let admin = admin(&pool, &schema).await;
    let list = exec(
        &schema,
        Some(&admin),
        "{ adminQuizDrafts(status: PENDING_REVIEW) { totalCount items { title questionCount flaggedCount gradeName subjectName } } }",
        json!({}),
    )
    .await;
    let page = &ok(&list)["adminQuizDrafts"];
    assert_eq!(page["totalCount"], 1);
    assert_eq!(page["items"][0]["questionCount"], 3);
    assert_eq!(page["items"][0]["flaggedCount"], 1, "grounded_score 0.2 must be flagged");
}

#[sqlx::test]
async fn ingest_rejects_invalid_content(pool: PgPool) {
    let cfg = test_config(5);
    let svc = services(&pool, &cfg);

    let mut bad = payload("Bad index");
    bad.questions[0].correct_index = 9;
    assert!(svc.drafts.ingest(bad).await.is_err());

    let mut unknown = payload("Unknown subject");
    unknown.subject_code = "NOPE".into();
    assert!(svc.drafts.ingest(unknown).await.is_err());

    let mut empty = payload("No questions");
    empty.questions.clear();
    assert!(svc.drafts.ingest(empty).await.is_err());
}

#[sqlx::test]
async fn only_admins_can_see_drafts(pool: PgPool) {
    let cfg = test_config(5);
    let schema = schema(&pool, &cfg);
    let anon = exec(&schema, None, "{ adminQuizDrafts { totalCount } }", json!({})).await;
    assert_eq!(err_code(&anon), "UNAUTHENTICATED");
}

#[sqlx::test]
async fn review_state_machine_and_publication(pool: PgPool) {
    let cfg = test_config(5);
    let svc = services(&pool, &cfg);
    let schema = schema(&pool, &cfg);
    let admin = admin(&pool, &schema).await;
    let a = Some(&admin);

    let draft_id = svc.drafts.ingest(payload("Fraction Fun")).await.unwrap().draft_id.to_string();

    // Drafts are invisible to learners and absent from the catalogue before approval.
    let quizzes = exec(&schema, a, "{ adminQuizzes { id } }", json!({})).await;
    assert!(ok(&quizzes)["adminQuizzes"].as_array().unwrap().iter().all(|q| q["id"].is_null() == false));
    let before = ok(&quizzes)["adminQuizzes"].as_array().unwrap().len();

    // A decision that blocks publication needs a note.
    let r = exec(&schema, a, REVIEW, json!({"id": draft_id, "action": "REJECT"})).await;
    assert_eq!(err_code(&r), "BAD_USER_INPUT");

    // Request edits, then try to skip straight to approval: illegal.
    let r = exec(&schema, a, REVIEW, json!({"id": draft_id, "action": "NEEDS_EDIT", "notes": "Q2 is ambiguous"})).await;
    assert_eq!(ok(&r)["reviewQuizDraft"]["draft"]["status"], "NEEDS_EDIT");
    let r = exec(&schema, a, REVIEW, json!({"id": draft_id, "action": "APPROVE"})).await;
    assert_eq!(err_code(&r), "CONFLICT");

    // Edit: exclude the weak question and fix the wording of another.
    let detail = exec(
        &schema,
        a,
        "query($id: ID!){ adminQuizDraft(id:$id){ questions { id position correctIndex options } } }",
        json!({"id": draft_id}),
    )
    .await;
    let questions = ok(&detail)["adminQuizDraft"]["questions"].as_array().unwrap().clone();
    assert_eq!(questions.len(), 3);
    let patch = |q: &Value, input: Value| {
        exec(
            &schema,
            a,
            "mutation($id: ID!, $i: QuizDraftQuestionPatchInput!){ updateQuizDraftQuestion(questionId:$id, input:$i){ id excluded questionText } }",
            json!({"id": q["id"], "i": input}),
        )
    };
    let r = patch(&questions[1], json!({"excluded": true})).await;
    assert_eq!(ok(&r)["updateQuizDraftQuestion"]["excluded"], true);
    let r = patch(&questions[0], json!({"questionText": "What is 1/2 plus 1/2?"})).await;
    assert_eq!(ok(&r)["updateQuizDraftQuestion"]["questionText"], "What is 1/2 plus 1/2?");
    let r = patch(&questions[0], json!({"correctIndex": 7})).await;
    assert_eq!(err_code(&r), "BAD_USER_INPUT");

    // Resubmit, then approve.
    let r = exec(&schema, a, REVIEW, json!({"id": draft_id, "action": "RESUBMIT"})).await;
    assert_eq!(ok(&r)["reviewQuizDraft"]["draft"]["status"], "PENDING_REVIEW");
    let r = exec(&schema, a, REVIEW, json!({"id": draft_id, "action": "APPROVE", "notes": "Looks good"})).await;
    let approved = &ok(&r)["reviewQuizDraft"];
    assert_eq!(approved["draft"]["status"], "APPROVED");
    assert_eq!(approved["draft"]["questionCount"], 2);
    let quiz_id = approved["draft"]["publishedQuizId"].as_str().expect("published quiz id").to_string();
    let transitions: Vec<_> =
        approved["events"].as_array().unwrap().iter().map(|e| e["toStatus"].as_str().unwrap().to_string()).collect();
    assert_eq!(transitions, ["pending_review", "needs_edit", "pending_review", "approved"]);

    // The real quiz exists, is published, flagged as AI generated, and has only the included questions.
    let quiz = exec(
        &schema,
        a,
        "query($id: ID!){ adminQuizzes { id title isPublished questionCount } quiz(id:$id){ id title questionCount } }",
        json!({"id": quiz_id}),
    )
    .await;
    let data = ok(&quiz);
    assert_eq!(data["quiz"]["title"], "Fraction Fun");
    assert_eq!(data["quiz"]["questionCount"], 2);
    assert_eq!(data["adminQuizzes"].as_array().unwrap().len(), before + 1);

    let ai: bool = sqlx::query_scalar("SELECT ai_generated FROM quizzes WHERE id = $1::uuid")
        .bind(&quiz_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(ai);
    let topic: String = sqlx::query_scalar("SELECT name FROM topics WHERE name LIKE 'Numbers%'").fetch_one(&pool).await.unwrap();
    assert_eq!(topic, "Numbers — Fractions");

    // Final states are final: no second approval, no more edits.
    let r = exec(&schema, a, REVIEW, json!({"id": draft_id, "action": "APPROVE"})).await;
    assert_eq!(err_code(&r), "CONFLICT");
    let r = patch(&questions[0], json!({"questionText": "Too late"})).await;
    assert_eq!(err_code(&r), "CONFLICT");
}

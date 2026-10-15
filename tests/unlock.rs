//! Progressive quiz catalogue: learners see a few quizzes per subject and unlock more by completing them.

mod common;

use common::*;
use learnquest::{auth::AuthUser, draft::model::IngestDraft, graphql::AppSchema};
use serde_json::{json, Value};
use sqlx::PgPool;

fn draft(title: &str, difficulty: &str) -> IngestDraft {
    serde_json::from_value(json!({
        "grade_code": "G4", "subject_code": "MATH", "strand": "Numbers", "sub_strand": "Fractions",
        "title": title, "difficulty": difficulty,
        "questions": [
            {"question_text": format!("{title}: what is 1/2 + 1/2?"), "options": ["1", "2", "1/4", "0"], "correct_index": 0, "concept": "Adding fractions"}
        ]
    }))
    .unwrap()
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

async fn learner(schema: &AppSchema, admin: &AuthUser, email: &str) -> AuthUser {
    let reg = exec(
        schema,
        None,
        "mutation($i: RegisterInput!){ register(input:$i){ user { id roles } } }",
        json!({"i": {"email": email, "password": "password-123"}}),
    )
    .await;
    let user = auth_from_payload(&ok(&reg)["register"]);
    let grades = exec(schema, Some(admin), "{ grades { id code } }", json!({})).await;
    let g4 = ok(&grades)["grades"].as_array().unwrap().iter().find(|g| g["code"] == "G4").unwrap()["id"].clone();
    let subjects = exec(schema, Some(admin), "query($g: ID!){ subjects(gradeId:$g){ id code } }", json!({"g": g4})).await;
    let math = ok(&subjects)["subjects"].as_array().unwrap().iter().find(|s| s["code"] == "MATH").unwrap()["id"].clone();
    let done = exec(
        schema,
        Some(&user),
        "mutation($i: CompleteOnboardingInput!){ completeOnboarding(input:$i){ onboardingCompleted } }",
        json!({"i": {"gradeId": g4, "subjectIds": [math]}}),
    )
    .await;
    assert_eq!(ok(&done)["completeOnboarding"]["onboardingCompleted"], true);
    user
}

async fn visible_titles(schema: &AppSchema, u: &AuthUser) -> Vec<String> {
    let r = exec(schema, Some(u), "{ quizzes { id title } }", json!({})).await;
    ok(&r)["quizzes"].as_array().unwrap().iter().map(|q| q["title"].as_str().unwrap().to_string()).collect()
}

async fn quiz_id(schema: &AppSchema, u: &AuthUser, title: &str) -> Value {
    let r = exec(schema, Some(u), "{ quizzes { id title } }", json!({})).await;
    ok(&r)["quizzes"].as_array().unwrap().iter().find(|q| q["title"] == title).unwrap_or_else(|| panic!("{title} not visible"))["id"].clone()
}

async fn complete(schema: &AppSchema, u: &AuthUser, quiz: Value) {
    let start = exec(schema, Some(u), "mutation($q: ID!){ startQuiz(quizId:$q){ id } }", json!({"q": quiz})).await;
    let attempt = ok(&start)["startQuiz"]["id"].clone();
    let sub = exec(schema, Some(u), "mutation($a: ID!){ submitQuiz(attemptId:$a){ attempt { status } } }", json!({"a": attempt})).await;
    assert_eq!(ok(&sub)["submitQuiz"]["attempt"]["status"], "SUBMITTED");
}

#[sqlx::test]
async fn catalogue_unlocks_as_the_learner_completes_quizzes(pool: PgPool) {
    let cfg = test_config(50);
    let svc = services(&pool, &cfg);
    let schema = schema(&pool, &cfg);
    let admin = login_admin(&pool, &schema).await;

    // Approved in this order; ranking is easy -> medium -> hard, then oldest first.
    for (title, difficulty) in
        [("A1", "hard"), ("A2", "easy"), ("A3", "medium"), ("A4", "easy"), ("A5", "medium"), ("A6", "hard")]
    {
        let created = svc.drafts.ingest(draft(title, difficulty)).await.unwrap();
        let r = exec(
            &schema,
            Some(&admin),
            "mutation($id: ID!){ reviewQuizDraft(draftId:$id, action: APPROVE){ draft { status } } }",
            json!({"id": created.draft_id.to_string()}),
        )
        .await;
        assert_eq!(ok(&r)["reviewQuizDraft"]["draft"]["status"], "APPROVED");
    }

    let sam = learner(&schema, &admin, "sam@example.com").await;
    let eve = learner(&schema, &admin, "eve@example.com").await;

    // Initially only the first three by difficulty are visible.
    assert_eq!(visible_titles(&schema, &sam).await, ["A2", "A3", "A4"]);
    let unlock = exec(
        &schema,
        Some(&sam),
        "{ myQuizUnlock { initialUnlocked unlockedPerCompletion subjects { total unlocked completed locked nextUnlockCount } } }",
        json!({}),
    )
    .await;
    let u = &ok(&unlock)["myQuizUnlock"];
    assert_eq!((u["initialUnlocked"].as_i64(), u["unlockedPerCompletion"].as_i64()), (Some(3), Some(2)));
    assert_eq!(u["subjects"][0], json!({"total": 6, "unlocked": 3, "completed": 0, "locked": 3, "nextUnlockCount": 2}));

    // A locked quiz cannot be fetched or started by id (it looks missing).
    let locked_id = {
        let r = exec(&schema, Some(&admin), "{ adminQuizzes { id title } }", json!({})).await;
        ok(&r)["adminQuizzes"].as_array().unwrap().iter().find(|q| q["title"] == "A5").unwrap()["id"].clone()
    };
    let fetched = exec(&schema, Some(&sam), "query($id: ID!){ quiz(id:$id){ id } }", json!({"id": locked_id})).await;
    assert!(ok(&fetched)["quiz"].is_null());
    let started = exec(&schema, Some(&sam), "mutation($q: ID!){ startQuiz(quizId:$q){ id } }", json!({"q": locked_id})).await;
    assert_eq!(err_code(&started), "NOT_FOUND");

    // One completion reveals two more (A5 and A1).
    complete(&schema, &sam, quiz_id(&schema, &sam, "A2").await).await;
    assert_eq!(visible_titles(&schema, &sam).await, ["A1", "A2", "A3", "A4", "A5"]);
    let unlock = exec(&schema, Some(&sam), "{ myQuizUnlock { subjects { unlocked completed locked nextUnlockCount } } }", json!({})).await;
    assert_eq!(ok(&unlock)["myQuizUnlock"]["subjects"][0], json!({"unlocked": 5, "completed": 1, "locked": 1, "nextUnlockCount": 1}));

    // A second completion reveals the rest; re-completing the same quiz would not.
    complete(&schema, &sam, quiz_id(&schema, &sam, "A4").await).await;
    assert_eq!(visible_titles(&schema, &sam).await.len(), 6);

    // Progress is per learner.
    assert_eq!(visible_titles(&schema, &eve).await, ["A2", "A3", "A4"]);
}

//! Admin can move a learner to another grade.

mod common;

use common::*;
use serde_json::json;
use sqlx::PgPool;

const SET_GRADE: &str = r#"mutation($s: ID!, $g: ID!, $subjects: [ID!]) {
  adminSetStudentGrade(studentId: $s, gradeId: $g, subjectIds: $subjects) { id gradeId gradeName }
}"#;

#[sqlx::test]
async fn admin_moves_a_learner_to_another_grade(pool: PgPool) {
    let cfg = test_config(5);
    let schema = schema(&pool, &cfg);
    services(&pool, &cfg).users.bootstrap_admin("admin@example.com", "admin-password-1").await.unwrap();
    let login = exec(
        &schema,
        None,
        "mutation { login(input:{email:\"admin@example.com\", password:\"admin-password-1\"}) { user { id roles } } }",
        json!({}),
    )
    .await;
    let admin = auth_from_payload(&ok(&login)["login"]);

    let grades = ok(&exec(&schema, Some(&admin), "{ grades { id code name } }", json!({})).await)["grades"].clone();
    let grade = |code: &str| grades.as_array().unwrap().iter().find(|g| g["code"] == code).unwrap().clone();
    let (g4, g5) = (grade("G4"), grade("G5"));
    let subjects_of = |g: &serde_json::Value| {
        let schema = &schema;
        let admin = &admin;
        let gid = g["id"].clone();
        async move {
            exec(schema, Some(admin), "query($g: ID!){ subjects(gradeId:$g){ id code } }", json!({"g": gid})).await
        }
    };
    let math4 = ok(&subjects_of(&g4).await)["subjects"].as_array().unwrap().iter().find(|s| s["code"] == "MATH").unwrap()["id"].clone();

    let reg = exec(
        &schema,
        None,
        "mutation($i: RegisterInput!){ register(input:$i){ user { id roles } } }",
        json!({"i": {"email": "sam@example.com", "password": "password-123"}}),
    )
    .await;
    let sam = auth_from_payload(&ok(&reg)["register"]);
    let done = exec(
        &schema,
        Some(&sam),
        "mutation($i: CompleteOnboardingInput!){ completeOnboarding(input:$i){ onboardingCompleted } }",
        json!({"i": {"gradeId": g4["id"], "subjectIds": [math4]}}),
    )
    .await;
    ok(&done);

    // Learners cannot do this.
    let forbidden = exec(&schema, Some(&sam), SET_GRADE, json!({"s": sam.id.to_string(), "g": g5["id"]})).await;
    assert_eq!(err_code(&forbidden), "FORBIDDEN");

    // Without subjectIds the learner keeps the subjects that exist in the new grade (Mathematics does).
    let moved = exec(&schema, Some(&admin), SET_GRADE, json!({"s": sam.id.to_string(), "g": g5["id"]})).await;
    assert_eq!(ok(&moved)["adminSetStudentGrade"]["gradeName"], g5["name"]);
    let profile = exec(&schema, Some(&sam), "{ myLearningProfile { gradeId subjectIds } }", json!({})).await;
    assert_eq!(ok(&profile)["myLearningProfile"]["gradeId"], g5["id"]);
    assert_eq!(ok(&profile)["myLearningProfile"]["subjectIds"].as_array().unwrap().len(), 1);

    // Subjects must be offered in the target grade.
    let bad = exec(&schema, Some(&admin), SET_GRADE, json!({"s": sam.id.to_string(), "g": g5["id"], "subjects": [uuid::Uuid::new_v4().to_string()]})).await;
    assert_eq!(err_code(&bad), "BAD_USER_INPUT");

    // Unknown users are reported as missing.
    let not_student = exec(&schema, Some(&admin), SET_GRADE, json!({"s": uuid::Uuid::new_v4().to_string(), "g": g4["id"]})).await;
    assert_eq!(err_code(&not_student), "NOT_FOUND");
}

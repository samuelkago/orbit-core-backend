//! End-to-end journey through the GraphQL schema against a real PostgreSQL database.
//! `#[sqlx::test]` creates a fresh, fully-migrated database per test.
//!
//! Requires DATABASE_URL (see .env.example); the DB user needs CREATEDB.

mod common;

use common::*;
use serde_json::{json, Value};
use sqlx::PgPool;

const REGISTER: &str = r#"
mutation($input: RegisterInput!) {
  register(input: $input) { accessToken refreshToken user { id email roles displayName } }
}"#;

struct Fixture {
    quiz_id: String,
    grade_id: String,
    subject_id: String,
    /// question id -> (correct option id, a wrong option id)
    options: Vec<(String, String, String)>,
    concept_a: String,
    concept_b: String,
}

/// Admin builds: Grade 4 / Mathematics / Fractions / 2 concepts / 4 questions / 1 published quiz.
async fn build_content(schema: &learnquest::graphql::AppSchema, pool: &PgPool) -> Fixture {
    let cfg = test_config(2);
    services(pool, &cfg).users.bootstrap_admin("admin@example.com", "admin-password-1").await.unwrap();
    let login = exec(
        schema,
        None,
        "mutation { login(input:{email:\"admin@example.com\", password:\"admin-password-1\"}) { user { id roles } } }",
        json!({}),
    )
    .await;
    let admin = auth_from_payload(&ok(&login)["login"]);
    assert!(admin.is_admin());
    let a = Some(&admin);

    let grades = exec(schema, a, "{ grades { id code } }", json!({})).await;
    let g4 = ok(&grades)["grades"].as_array().unwrap().iter().find(|g| g["code"] == "G4").unwrap()["id"].clone();
    let subjects = exec(schema, a, "query($g: ID!){ subjects(gradeId:$g){ id code } }", json!({"g": g4})).await;
    let math =
        ok(&subjects)["subjects"].as_array().unwrap().iter().find(|s| s["code"] == "MATH").unwrap()["id"].clone();

    let topic = exec(
        schema,
        a,
        "mutation($i: CreateTopicInput!){ createTopic(input:$i){ id } }",
        json!({"i": {"gradeId": g4, "subjectId": math, "name": "Fractions"}}),
    )
    .await;
    let topic_id = ok(&topic)["createTopic"]["id"].clone();

    let mut concepts = vec![];
    for name in ["Adding fractions", "Comparing fractions"] {
        let c = exec(
            schema,
            a,
            "mutation($i: CreateConceptInput!){ createConcept(input:$i){ id } }",
            json!({"i": {"topicId": topic_id, "name": name}}),
        )
        .await;
        concepts.push(ok(&c)["createConcept"]["id"].clone());
    }

    let mut options = vec![];
    let mut question_ids = vec![];
    for (i, concept) in [&concepts[0], &concepts[0], &concepts[1], &concepts[1]].into_iter().enumerate() {
        let q = exec(
            schema,
            a,
            "mutation($i: CreateQuestionInput!){ createQuestion(input:$i){ id isPublished options { id isCorrect } } }",
            json!({"i": {
                "conceptId": concept,
                "questionText": format!("Question {i}?"),
                "explanation": "Because maths.",
                "publish": true,
                "options": [
                    {"optionText": "wrong one", "isCorrect": false},
                    {"optionText": "right one", "isCorrect": true},
                    {"optionText": "wrong two", "isCorrect": false}
                ]
            }}),
        )
        .await;
        let q = &ok(&q)["createQuestion"];
        assert_eq!(q["isPublished"], true);
        let opts = q["options"].as_array().unwrap();
        let right = opts.iter().find(|o| o["isCorrect"] == true).unwrap()["id"].clone();
        let wrong = opts.iter().find(|o| o["isCorrect"] == false).unwrap()["id"].clone();
        options.push((id(&q["id"]), id(&right), id(&wrong)));
        question_ids.push(q["id"].clone());
    }

    // Draft quiz first, then publish (exercises the two-step admin flow).
    let quiz = exec(
        schema,
        a,
        "mutation($i: CreateQuizInput!){ createQuiz(input:$i){ id isPublished questionCount } }",
        json!({"i": {"title": "Fractions Practice 01", "gradeId": g4, "subjectId": math, "topicId": topic_id,
                     "difficulty": "EASY", "questionIds": question_ids}}),
    )
    .await;
    let quiz = &ok(&quiz)["createQuiz"];
    assert_eq!(quiz["isPublished"], false);
    assert_eq!(quiz["questionCount"], 4);
    let quiz_id = quiz["id"].clone();
    let published =
        exec(schema, a, "mutation($id: ID!){ publishQuiz(id:$id){ isPublished } }", json!({"id": quiz_id})).await;
    assert_eq!(ok(&published)["publishQuiz"]["isPublished"], true);

    Fixture {
        quiz_id: id(&quiz_id),
        grade_id: id(&g4),
        subject_id: id(&math),
        options,
        concept_a: id(&concepts[0]),
        concept_b: id(&concepts[1]),
    }
}

async fn answer(
    schema: &learnquest::graphql::AppSchema,
    u: &learnquest::auth::AuthUser,
    attempt: &str,
    q: &str,
    opt: &str,
) -> Value {
    exec(
        schema, Some(u),
        "mutation($a: ID!, $q: ID!, $o: ID!){ answerQuestion(attemptId:$a, questionId:$q, optionId:$o, timeSpentSeconds: 7)
           { isCorrect correctOptionId explanation pointsAwarded answeredQuestions totalQuestions } }",
        json!({"a": attempt, "q": q, "o": opt}),
    ).await
}

const SUBMIT: &str = r#"
mutation($a: ID!){ submitQuiz(attemptId:$a){
  passed correctAnswers totalQuestions score percentage
  xp { correctAnswersXp completionBonus perfectBonus total }
  level { level totalXp nextLevelXp } previousLevel leveledUp
  streak { current longest activeToday }
  masteryChanges { conceptId before after }
  review { questionId isCorrect correctOptionId selectedOptionId options { isCorrect } }
  attempt { status earnedXp }
}}"#;

#[sqlx::test(migrations = "./migrations")]
async fn full_learner_journey(pool: PgPool) {
    let cfg = test_config(2); // 2 free quizzes/day keeps the limit test short
    let schema = schema(&pool, &cfg);
    let fx = build_content(&schema, &pool).await;

    // ---- register + authorisation basics ----------------------------------------
    let reg = exec(
        &schema,
        None,
        REGISTER,
        json!({"input": {
        "email": "Sam@Example.com", "password": "password-123", "firstName": "Samuel", "lastName": "O"}}),
    )
    .await;
    let payload = &ok(&reg)["register"];
    assert_eq!(payload["user"]["email"], "sam@example.com", "emails are normalised");
    assert_eq!(payload["user"]["roles"], json!(["learner"]));
    let sam = auth_from_payload(payload);
    let s = Some(&sam);
    let onboarding = exec(
        &schema,
        s,
        "mutation($input: CompleteOnboardingInput!){ completeOnboarding(input:$input){ onboardingCompleted } }",
        json!({"input": {"gradeId": fx.grade_id, "subjectIds": [fx.subject_id]}}),
    )
    .await;
    assert_eq!(ok(&onboarding)["completeOnboarding"]["onboardingCompleted"], true);

    let dup =
        exec(&schema, None, REGISTER, json!({"input": {"email": "sam@example.com", "password": "password-123"}})).await;
    assert_eq!(err_code(&dup), "CONFLICT");

    // `grades` is public (it feeds sign-up), so use a learner-only query for the anonymous check.
    let anon = exec(&schema, None, "{ quizzes { id } }", json!({})).await;
    assert_eq!(err_code(&anon), "UNAUTHENTICATED");

    let forbidden =
        exec(&schema, s, "mutation { createGrade(input:{name:\"X\", code:\"X\", levelNumber: 9}){ id } }", json!({}))
            .await;
    assert_eq!(err_code(&forbidden), "FORBIDDEN");

    let admin_query = exec(&schema, s, "{ adminQuestions { id } }", json!({})).await;
    assert_eq!(err_code(&admin_query), "FORBIDDEN");

    // ---- learners can never query the answer key -------------------------------------
    let leak = exec(
        &schema,
        s,
        "query($id: ID!){ quiz(id:$id){ questions { options { isCorrect } } } }",
        json!({"id": fx.quiz_id}),
    )
    .await;
    assert!(
        leak["errors"][0]["message"].as_str().unwrap().contains("isCorrect"),
        "schema must not expose isCorrect to learners: {leak:#}"
    );

    let quiz = exec(
        &schema,
        s,
        "query($id: ID!){ quiz(id:$id){ title questionCount questions { id order options { id optionText } } } }",
        json!({"id": fx.quiz_id}),
    )
    .await;
    let quiz = &ok(&quiz)["quiz"];
    assert_eq!(quiz["questionCount"], 4);
    assert_eq!(quiz["questions"].as_array().unwrap().len(), 4);
    assert_eq!(quiz["questions"][0]["options"].as_array().unwrap().len(), 3);

    // ---- attempt 1: 3/4 correct ---------------------------------------------------------
    let start = exec(
        &schema,
        s,
        "mutation($q: ID!){ startQuiz(quizId:$q){ id status totalQuestions } }",
        json!({"q": fx.quiz_id}),
    )
    .await;
    let attempt1 = id(&ok(&start)["startQuiz"]["id"]);
    assert_eq!(ok(&start)["startQuiz"]["status"], "IN_PROGRESS");

    // Starting again resumes the same attempt and does not use another free slot.
    let again = exec(&schema, s, "mutation($q: ID!){ startQuiz(quizId:$q){ id } }", json!({"q": fx.quiz_id})).await;
    assert_eq!(id(&ok(&again)["startQuiz"]["id"]), attempt1);

    let (q0, right0, _) = &fx.options[0];
    let (q1, _, wrong1) = &fx.options[1];
    let (q2, right2, _) = &fx.options[2];
    let (q3, right3, _) = &fx.options[3];

    let r = answer(&schema, &sam, &attempt1, q0, right0).await;
    assert_eq!(ok(&r)["answerQuestion"]["isCorrect"], true);
    assert_eq!(ok(&r)["answerQuestion"]["pointsAwarded"], 10);
    assert_eq!(ok(&r)["answerQuestion"]["answeredQuestions"], 1);

    let r = answer(&schema, &sam, &attempt1, q1, wrong1).await;
    assert_eq!(ok(&r)["answerQuestion"]["isCorrect"], false);
    assert_eq!(ok(&r)["answerQuestion"]["pointsAwarded"], 0);
    assert_eq!(ok(&r)["answerQuestion"]["explanation"], "Because maths.");

    // answers are final
    let dupe = answer(&schema, &sam, &attempt1, q1, &fx.options[1].1).await;
    assert_eq!(err_code(&dupe), "CONFLICT");

    // an option from a different question is rejected
    let bad = answer(&schema, &sam, &attempt1, q2, right3).await;
    assert_eq!(err_code(&bad), "BAD_USER_INPUT");

    answer(&schema, &sam, &attempt1, q2, right2).await;
    answer(&schema, &sam, &attempt1, q3, right3).await;

    // another learner cannot see or touch this attempt
    let eve = auth_from_payload(
        &ok(&exec(&schema, None, REGISTER, json!({"input": {"email": "eve@example.com", "password": "password-123"}}))
            .await)["register"],
    );
    let snoop = exec(&schema, Some(&eve), "query($a: ID!){ quizAttempt(id:$a){ id } }", json!({"a": attempt1})).await;
    assert_eq!(err_code(&snoop), "NOT_FOUND");
    let steal = exec(&schema, Some(&eve), SUBMIT, json!({"a": attempt1})).await;
    assert_eq!(err_code(&steal), "NOT_FOUND");

    // resume view exposes answers given so far
    let resume = exec(
        &schema,
        s,
        "query($a: ID!){ quizAttempt(id:$a){ answeredQuestions answers { questionId isCorrect } } }",
        json!({"a": attempt1}),
    )
    .await;
    assert_eq!(ok(&resume)["quizAttempt"]["answers"].as_array().unwrap().len(), 4);

    // ---- submit: score, XP, mastery, streak -------------------------------------------------
    let res = exec(&schema, s, SUBMIT, json!({"a": attempt1})).await;
    let r1 = &ok(&res)["submitQuiz"];
    assert_eq!(r1["correctAnswers"], 3);
    assert_eq!(r1["score"], 30);
    assert_eq!(r1["percentage"], 75.0);
    assert_eq!(r1["passed"], true);
    assert_eq!(r1["xp"], json!({"correctAnswersXp": 30, "completionBonus": 25, "perfectBonus": 0, "total": 55}));
    assert_eq!(r1["level"]["level"], 1);
    assert_eq!(r1["leveledUp"], false);
    assert_eq!(r1["streak"]["current"], 1);
    assert_eq!(r1["streak"]["activeToday"], true);
    assert_eq!(r1["attempt"]["status"], "SUBMITTED");
    let mc = r1["masteryChanges"].as_array().unwrap();
    assert_eq!(mc.len(), 2);
    let a_change = mc.iter().find(|m| m["conceptId"] == json!(fx.concept_a)).unwrap();
    let b_change = mc.iter().find(|m| m["conceptId"] == json!(fx.concept_b)).unwrap();
    assert_eq!(a_change["before"], Value::Null);
    assert_eq!(a_change["after"], 50.0); // 1 of 2 correct, first observation
    assert_eq!(b_change["after"], 100.0);
    // review reveals the key only now
    let rev = r1["review"].as_array().unwrap();
    assert_eq!(rev.len(), 4);
    assert_eq!(rev[1]["isCorrect"], false);
    assert_eq!(rev[1]["correctOptionId"], json!(fx.options[1].1));
    assert_eq!(rev[1]["selectedOptionId"], json!(fx.options[1].2));

    // submit is idempotent: same result, XP not awarded twice
    let res2 = exec(&schema, s, SUBMIT, json!({"a": attempt1})).await;
    assert_eq!(ok(&res2)["submitQuiz"]["xp"]["total"], 55);
    let dash = exec(&schema, s, "{ myDashboard { user { totalXp } level { level totalXp } } }", json!({})).await;
    assert_eq!(ok(&dash)["myDashboard"]["user"]["totalXp"], 55, "no double award");

    // answering after submission is rejected
    let late = answer(&schema, &sam, &attempt1, q0, right0).await;
    assert_eq!(err_code(&late), "CONFLICT");

    // stored result can be fetched again later
    let stored = exec(
        &schema,
        s,
        "query($a: ID!){ quizResult(attemptId:$a){ percentage xp { total } masteryChanges { after } } }",
        json!({"a": attempt1}),
    )
    .await;
    assert_eq!(ok(&stored)["quizResult"]["xp"]["total"], 55);

    // ---- attempt 2: perfect run -> bonus XP, mastery blends, level up ------------------------------
    let start2 = exec(&schema, s, "mutation($q: ID!){ startQuiz(quizId:$q){ id } }", json!({"q": fx.quiz_id})).await;
    let attempt2 = id(&ok(&start2)["startQuiz"]["id"]);
    assert_ne!(attempt1, attempt2);
    for (q, right, _) in &fx.options {
        answer(&schema, &sam, &attempt2, q, right).await;
    }
    let res = exec(&schema, s, SUBMIT, json!({"a": attempt2})).await;
    let r2 = &ok(&res)["submitQuiz"];
    assert_eq!(r2["xp"], json!({"correctAnswersXp": 40, "completionBonus": 25, "perfectBonus": 50, "total": 115}));
    assert_eq!(r2["previousLevel"], 1);
    assert_eq!(r2["level"]["level"], 2);
    assert_eq!(r2["level"]["totalXp"], 170);
    assert_eq!(r2["leveledUp"], true);
    assert_eq!(r2["streak"]["current"], 1, "same day does not extend the streak");
    let a2 = r2["masteryChanges"].as_array().unwrap().iter().find(|m| m["conceptId"] == json!(fx.concept_a)).unwrap();
    assert_eq!(a2["before"], 50.0);
    assert_eq!(a2["after"], 65.0); // 50*0.7 + 100*0.3

    // ---- free-tier limit (2/day in this test) --------------------------------------------------------
    let limited = exec(&schema, s, "mutation($q: ID!){ startQuiz(quizId:$q){ id } }", json!({"q": fx.quiz_id})).await;
    assert_eq!(err_code(&limited), "LIMIT_REACHED");

    // ---- dashboard + mastery read models ------------------------------------------------------------------
    let dash = exec(
        &schema,
        s,
        r#"{ myDashboard {
        level { level totalXp nextLevelXp xpToNextLevel }
        streak { current longest activeToday }
        today { questionsAnswered correctAnswers accuracyPercent quizzesStarted quizzesRemaining }
        subjects { subjectName masteryPercent conceptsPracticed }
        continueLearning { quiz { title } attemptId }
      } myMastery { conceptName masteryScore attempts correctAttempts incorrectAttempts bestScore } }"#,
        json!({}),
    )
    .await;
    let d = ok(&dash);
    assert_eq!(d["myDashboard"]["level"]["level"], 2);
    assert_eq!(d["myDashboard"]["level"]["nextLevelXp"], 250);
    assert_eq!(d["myDashboard"]["streak"]["current"], 1);
    assert_eq!(d["myDashboard"]["today"]["questionsAnswered"], 8);
    assert_eq!(d["myDashboard"]["today"]["correctAnswers"], 7);
    assert_eq!(d["myDashboard"]["today"]["accuracyPercent"], 87.5);
    assert_eq!(d["myDashboard"]["today"]["quizzesRemaining"], 0);
    assert_eq!(d["myDashboard"]["subjects"][0]["subjectName"], "Mathematics");
    assert_eq!(d["myDashboard"]["subjects"][0]["conceptsPracticed"], 2);
    // (65 + 100) / 2
    assert_eq!(d["myDashboard"]["subjects"][0]["masteryPercent"], 82.5);
    let m = d["myMastery"].as_array().unwrap();
    let adding = m.iter().find(|x| x["conceptName"] == "Adding fractions").unwrap();
    assert_eq!(adding["attempts"], 4);
    assert_eq!(adding["correctAttempts"], 3);
    assert_eq!(adding["incorrectAttempts"], 1);
    assert_eq!(adding["bestScore"], 100.0);
    assert!(d["myDashboard"]["continueLearning"]["quiz"]["title"].is_string());
}

#[sqlx::test(migrations = "./migrations")]
async fn admin_content_rules(pool: PgPool) {
    let cfg = test_config(5);
    let schema = schema(&pool, &cfg);
    services(&pool, &cfg).users.bootstrap_admin("admin@example.com", "admin-password-1").await.unwrap();
    let admin = auth_from_payload(&ok(&exec(&schema, None,
        "mutation { login(input:{email:\"admin@example.com\", password:\"admin-password-1\"}) { user { id roles } } }", json!({})).await)["login"]);
    let a = Some(&admin);

    let grades = exec(&schema, a, "{ grades { id code } }", json!({})).await;
    let g1 = ok(&grades)["grades"][0]["id"].clone();
    let subjects = exec(&schema, a, "query($g: ID!){ subjects(gradeId:$g){ id } }", json!({"g": g1})).await;
    let subj = ok(&subjects)["subjects"][0]["id"].clone();
    let topic = ok(&exec(
        &schema,
        a,
        "mutation($i: CreateTopicInput!){ createTopic(input:$i){ id } }",
        json!({"i": {"gradeId": g1, "subjectId": subj, "name": "T"}}),
    )
    .await)["createTopic"]["id"]
        .clone();
    let concept = ok(&exec(
        &schema,
        a,
        "mutation($i: CreateConceptInput!){ createConcept(input:$i){ id } }",
        json!({"i": {"topicId": topic, "name": "C"}}),
    )
    .await)["createConcept"]["id"]
        .clone();

    // invalid option sets
    for opts in [
        json!([{"optionText":"a","isCorrect":true}]), // too few
        json!([{"optionText":"a","isCorrect":false},{"optionText":"b","isCorrect":false}]), // none correct
        json!([{"optionText":"a","isCorrect":true},{"optionText":"b","isCorrect":true}]), // two correct
    ] {
        let r = exec(
            &schema,
            a,
            "mutation($i: CreateQuestionInput!){ createQuestion(input:$i){ id } }",
            json!({"i": {"conceptId": concept, "questionText": "Q?", "options": opts}}),
        )
        .await;
        assert_eq!(err_code(&r), "BAD_USER_INPUT");
    }

    // draft question -> a quiz containing it cannot be published until the question is
    let draft = ok(&exec(
        &schema,
        a,
        "mutation($i: CreateQuestionInput!){ createQuestion(input:$i){ id isPublished } }",
        json!({"i": {"conceptId": concept, "questionText": "Q?", "options": [
            {"optionText":"a","isCorrect":true},{"optionText":"b","isCorrect":false}]}}),
    )
    .await)["createQuestion"]
        .clone();
    assert_eq!(draft["isPublished"], false);

    let quiz = ok(&exec(
        &schema,
        a,
        "mutation($i: CreateQuizInput!){ createQuiz(input:$i){ id } }",
        json!({"i": {"title": "Q", "gradeId": g1, "subjectId": subj, "questionIds": [draft["id"]]}}),
    )
    .await)["createQuiz"]["id"]
        .clone();
    let r = exec(&schema, a, "mutation($id: ID!){ publishQuiz(id:$id){ id } }", json!({"id": quiz})).await;
    assert_eq!(err_code(&r), "BAD_USER_INPUT");

    ok(&exec(&schema, a, "mutation($id: ID!){ publishQuestion(id:$id){ isPublished } }", json!({"id": draft["id"]}))
        .await);
    let r = exec(&schema, a, "mutation($id: ID!){ publishQuiz(id:$id){ isPublished } }", json!({"id": quiz})).await;
    assert_eq!(ok(&r)["publishQuiz"]["isPublished"], true);

    // unknown question id / bad id format
    let r = exec(&schema, a, "mutation($i: CreateQuizInput!){ createQuiz(input:$i){ id } }",
        json!({"i": {"title": "Q", "gradeId": g1, "subjectId": subj, "questionIds": ["00000000-0000-0000-0000-000000000000"]}})).await;
    assert_eq!(err_code(&r), "BAD_USER_INPUT");
    let r = exec(&schema, a, "query { adminQuestion(id: \"nope\") { id } }", json!({})).await;
    assert_eq!(err_code(&r), "BAD_USER_INPUT");

    // duplicate grade code
    let r = exec(
        &schema,
        a,
        "mutation { createGrade(input:{name:\"Dup\", code:\"g1\", levelNumber: 1}){ id } }",
        json!({}),
    )
    .await;
    assert_eq!(err_code(&r), "CONFLICT");

    // topic for a subject that the grade doesn't offer
    let new_subject =
        ok(&exec(&schema, a, "mutation { createSubject(input:{name:\"Art\", code:\"ART\"}){ id } }", json!({})).await)
            ["createSubject"]["id"]
            .clone();
    let r = exec(
        &schema,
        a,
        "mutation($i: CreateTopicInput!){ createTopic(input:$i){ id } }",
        json!({"i": {"gradeId": g1, "subjectId": new_subject, "name": "Drawing"}}),
    )
    .await;
    assert_eq!(err_code(&r), "BAD_USER_INPUT");
    ok(&exec(
        &schema,
        a,
        "mutation($g: ID!, $s: ID!){ assignSubjectToGrade(gradeId:$g, subjectId:$s){ id } }",
        json!({"g": g1, "s": new_subject}),
    )
    .await);
    ok(&exec(
        &schema,
        a,
        "mutation($i: CreateTopicInput!){ createTopic(input:$i){ id } }",
        json!({"i": {"gradeId": g1, "subjectId": new_subject, "name": "Drawing"}}),
    )
    .await);
}

#[sqlx::test(migrations = "./migrations")]
async fn tokens_login_and_refresh(pool: PgPool) {
    let cfg = test_config(5);
    let schema = schema(&pool, &cfg);

    let reg =
        exec(&schema, None, REGISTER, json!({"input": {"email": "a@example.com", "password": "password-123"}})).await;
    let refresh = id(&ok(&reg)["register"]["refreshToken"]);
    let access = id(&ok(&reg)["register"]["accessToken"]);

    // wrong password / unknown user give the same error
    let wrong = exec(
        &schema,
        None,
        "mutation { login(input:{email:\"a@example.com\", password:\"nope-nope-1\"}){ accessToken } }",
        json!({}),
    )
    .await;
    let unknown = exec(
        &schema,
        None,
        "mutation { login(input:{email:\"zzz@example.com\", password:\"nope-nope-1\"}){ accessToken } }",
        json!({}),
    )
    .await;
    assert_eq!(err_code(&wrong), "UNAUTHENTICATED");
    assert_eq!(wrong["errors"][0]["message"], unknown["errors"][0]["message"]);

    // weak password
    let weak = exec(&schema, None, REGISTER, json!({"input": {"email": "b@example.com", "password": "short"}})).await;
    assert_eq!(err_code(&weak), "BAD_USER_INPUT");

    // refresh works with a refresh token, not with an access token
    let ok_refresh = exec(
        &schema,
        None,
        "mutation($t: String!){ refreshToken(refreshToken:$t){ accessToken user { email } } }",
        json!({"t": refresh}),
    )
    .await;
    assert_eq!(ok(&ok_refresh)["refreshToken"]["user"]["email"], "a@example.com");
    let bad_refresh = exec(
        &schema,
        None,
        "mutation($t: String!){ refreshToken(refreshToken:$t){ accessToken } }",
        json!({"t": access}),
    )
    .await;
    assert_eq!(err_code(&bad_refresh), "UNAUTHENTICATED");
}

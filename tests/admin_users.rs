//! Admins can create and list other administrators.

mod common;

use common::*;
use learnquest::auth::AuthUser;
use serde_json::json;
use sqlx::PgPool;

async fn login_admin(pool: &PgPool, schema: &learnquest::graphql::AppSchema) -> AuthUser {
    services(pool, &test_config(5)).users.bootstrap_admin("admin@example.com", "admin-password-1").await.unwrap();
    let login = exec(
        schema,
        None,
        "mutation { login(input:{email:\"admin@example.com\", password:\"admin-password-1\"}) { user { id roles } } }",
        json!({}),
    )
    .await;
    auth_from_payload(&ok(&login)["login"])
}

#[sqlx::test]
async fn admin_can_create_and_list_administrators(pool: PgPool) {
    let cfg = test_config(5);
    let schema = schema(&pool, &cfg);
    let admin = login_admin(&pool, &schema).await;

    let denied = exec(
        &schema,
        None,
        r#"mutation { adminCreateAdministrator(email:"x@y.com", password:"password-123") { id } }"#,
        json!({}),
    )
    .await;
    assert_eq!(err_code(&denied), "UNAUTHENTICATED");

    let created = exec(
        &schema,
        Some(&admin),
        r#"mutation($e:String!,$p:String!,$f:String){
          adminCreateAdministrator(email:$e, password:$p, firstName:$f) { id email displayName roles }
        }"#,
        json!({"e": "colleague@example.com", "p": "secure-pass-1", "f": "Amina"}),
    )
    .await;
    let user = &ok(&created)["adminCreateAdministrator"];
    assert_eq!(user["email"], "colleague@example.com");
    assert!(user["roles"].as_array().unwrap().iter().any(|r| r == "admin"));

    let again = exec(
        &schema,
        Some(&admin),
        r#"mutation { adminCreateAdministrator(email:"colleague@example.com", password:"secure-pass-2") { id } }"#,
        json!({}),
    )
    .await;
    assert_eq!(err_code(&again), "CONFLICT");

    let list = exec(&schema, Some(&admin), "{ adminAdministrators { email roles } }", json!({})).await;
    let emails: Vec<_> = ok(&list)["adminAdministrators"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["email"].as_str().unwrap().to_string())
        .collect();
    assert!(emails.contains(&"admin@example.com".to_string()));
    assert!(emails.contains(&"colleague@example.com".to_string()));
}

#[sqlx::test]
async fn existing_learner_can_be_promoted(pool: PgPool) {
    let cfg = test_config(5);
    let schema = schema(&pool, &cfg);
    let admin = login_admin(&pool, &schema).await;

    let reg = exec(
        &schema,
        None,
        "mutation($i: RegisterInput!){ register(input:$i){ user { id roles } } }",
        json!({"i": {"email": "learner@example.com", "password": "password-123"}}),
    )
    .await;
    assert!(!ok(&reg)["register"]["user"]["roles"].as_array().unwrap().iter().any(|r| r == "admin"));

    let promoted = exec(
        &schema,
        Some(&admin),
        r#"mutation { adminCreateAdministrator(email:"learner@example.com", password:"new-admin-pw") { email roles } }"#,
        json!({}),
    )
    .await;
    let roles = ok(&promoted)["adminCreateAdministrator"]["roles"].as_array().unwrap();
    assert!(roles.iter().any(|r| r == "admin"));
    assert!(roles.iter().any(|r| r == "learner"));
}

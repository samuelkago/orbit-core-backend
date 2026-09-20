//! Keeps documentation honest: every ```graphql block in docs/graphql-queries.md must be
//! valid against the real schema. No database is needed: validation runs before any
//! resolver touches the DB, and anonymous execution stops at the auth guard.

mod common;

use async_graphql::Request;
use common::*;
use sqlx::postgres::PgPoolOptions;
use std::time::Duration;

fn graphql_blocks(md: &str) -> Vec<(usize, String)> {
    let mut blocks = vec![];
    let mut current: Option<(usize, String)> = None;
    for (i, line) in md.lines().enumerate() {
        match (&mut current, line.trim_start()) {
            (None, l) if l.starts_with("```graphql") => current = Some((i + 1, String::new())),
            (Some(_), "```") => blocks.push(current.take().unwrap()),
            (Some((_, buf)), _) => {
                buf.push_str(line);
                buf.push('\n');
            }
            _ => {}
        }
    }
    blocks
}

#[tokio::test]
async fn every_documented_operation_is_valid_against_the_schema() {
    // A lazy pool never connects unless a resolver actually reaches the database.
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(300))
        .connect_lazy("postgres://nobody@127.0.0.1:1/none")
        .unwrap();
    let cfg = test_config(5);
    let schema = schema(&pool, &cfg);

    let md = std::fs::read_to_string("docs/graphql-queries.md").expect("docs/graphql-queries.md");
    let blocks = graphql_blocks(&md);
    assert!(blocks.len() >= 25, "expected the cookbook to contain many operations, found {}", blocks.len());

    let mut failures = vec![];
    for (line, query) in &blocks {
        let resp = serde_json::to_value(schema.execute(Request::new(query)).await).unwrap();
        for e in resp["errors"].as_array().into_iter().flatten() {
            let has_code = e["extensions"]["code"].is_string(); // our own runtime errors (auth, input, ...)
            let msg = e["message"].as_str().unwrap_or_default();
            let missing_variable = msg.to_lowercase().contains("variable");
            if !has_code && !missing_variable {
                failures.push(format!("docs/graphql-queries.md:{line}: {msg}"));
            }
        }
    }
    assert!(failures.is_empty(), "invalid GraphQL in docs:\n{}", failures.join("\n"));
}

#[test]
fn schema_file_is_up_to_date() {
    let current = learnquest::graphql::schema_builder().finish().sdl();
    let on_disk = std::fs::read_to_string("docs/schema.graphql").expect("docs/schema.graphql");
    assert_eq!(on_disk.trim(), current.trim(), "docs/schema.graphql is stale; run `make schema`");
}

use anyhow::Context;
use learnquest::{auth::password::hash_password, config::Config, db};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let cfg = Config::from_env()?;
    let pool = db::connect(&cfg.database_url, cfg.db_max_connections).await?;
    sqlx::migrate!().run(&pool).await?;

    let password_hash = hash_password("OrbitDemo123!".to_owned()).await?;

    for (email, first_name, tier, xp, level) in [
        ("free.student@orbit.local", "Maya", "free", 240_i64, 3_i32),
        ("premium.student@orbit.local", "Leo", "premium", 1240_i64, 12_i32),
        ("kago.samuel.mburu@gmail.com", "Samuel", "premium", 1240_i64, 12_i32),
        ("samkb254@gmail.com", "Sam", "quiz_resources", 640_i64, 7_i32),
    ] {
        let id: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO users (email, password_hash, first_name, display_name, account_tier, premium_expires_at, total_xp, current_level)
             VALUES ($1, $2, $3, $3, $4, CASE WHEN $4 <> 'free' THEN NOW() + INTERVAL '1 month' END, $5, $6)
             ON CONFLICT (email) DO UPDATE SET
               first_name = COALESCE(users.first_name, EXCLUDED.first_name),
               display_name = COALESCE(users.display_name, EXCLUDED.display_name),
               account_tier = EXCLUDED.account_tier, premium_expires_at = EXCLUDED.premium_expires_at,
               total_xp = EXCLUDED.total_xp,
               current_level = EXCLUDED.current_level
             RETURNING id",
        )
        .bind(email)
        .bind(&password_hash)
        .bind(first_name)
        .bind(tier)
        .bind(xp)
        .bind(level)
        .fetch_one(&pool)
        .await
        .context("upsert demo learner")?;
        sqlx::query(
            "INSERT INTO user_roles (user_id, role_id) SELECT $1, id FROM roles WHERE name = 'learner'
             ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .execute(&pool)
        .await?;
        sqlx::query(
            "INSERT INTO learner_profiles (user_id, grade_id, onboarding_completed)
             SELECT $1, id, TRUE FROM grades WHERE code = 'G4'
             ON CONFLICT (user_id) DO UPDATE SET grade_id = EXCLUDED.grade_id, onboarding_completed = TRUE",
        )
        .bind(id)
        .execute(&pool)
        .await?;
        sqlx::query(
            "INSERT INTO learner_subjects (user_id, subject_id)
             SELECT $1, id FROM subjects WHERE code = 'MATH'
             ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .execute(&pool)
        .await?;
    }

    println!("KICD-aligned grades and active subject mappings ready through migrations.");
    println!("Placeholder quizzes are not reseeded; use the reviewed JSON content pipeline.");
    println!("Demo learners ready (password: OrbitDemo123!):");
    println!("  free.student@orbit.local      [free]");
    println!("  premium.student@orbit.local   [premium]");
    println!("  kago.samuel.mburu@gmail.com   [premium]");
    println!("  samkb254@gmail.com             [quiz + grade resources]");
    Ok(())
}

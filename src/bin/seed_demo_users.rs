use anyhow::Context;
use learnquest::{auth::password::hash_password, config::Config, db};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let cfg = Config::from_env()?;
    let pool = db::connect(&cfg.database_url, cfg.db_max_connections).await?;
    sqlx::migrate!().run(&pool).await?;

    sqlx::raw_sql(include_str!("../../seeds/cbc_all_grades.sql"))
        .execute(&pool)
        .await
        .context("seed all-grade CBC/CBE starter catalogue")?;

    // `raw_sql` intentionally supports the seed file's multiple statements and
    // transaction. Keeping the SQL as the single curriculum source avoids a
    // second implementation while removing the external `psql` dependency.
    sqlx::raw_sql(include_str!("../../seeds/demo_grade4_math.sql"))
        .execute(&pool)
        .await
        .context("seed Grade 4 Maths curriculum")?;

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

    println!("CBC/CBE starter catalogue ready: 12 grades, 144 grade-subject quizzes, 432 questions");
    println!("Grade 4 Mathematics extension ready: 3 topics, 10 concepts, 50 questions, 5 quizzes");
    println!("Starter questions require teacher/editor review before classroom use.");
    println!("Demo learners ready (password: OrbitDemo123!):");
    println!("  free.student@orbit.local      [free]");
    println!("  premium.student@orbit.local   [premium]");
    println!("  kago.samuel.mburu@gmail.com   [premium]");
    println!("  samkb254@gmail.com             [quiz + grade resources]");
    Ok(())
}

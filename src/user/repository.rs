use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::model::{LeaderboardEntry, LeaderboardPeriod, LearningProfile, NewUser, UserRecord};
use crate::{error::AppResult, gamification::level};

const COLS: &str = "id, email, username, password_hash, first_name, last_name, display_name, status,
                    email_verified_at, last_login_at, total_xp, current_level,
                    CASE WHEN account_tier <> 'free' AND premium_expires_at > NOW() THEN account_tier ELSE 'free' END AS account_tier,
                    premium_expires_at, created_at, updated_at";

pub async fn insert_user<'e>(ex: impl PgExecutor<'e>, u: &NewUser) -> AppResult<UserRecord> {
    Ok(sqlx::query_as::<_, UserRecord>(&format!(
        "INSERT INTO users (email, username, password_hash, first_name, last_name, display_name)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING {COLS}"
    ))
    .bind(&u.email)
    .bind(&u.username)
    .bind(&u.password_hash)
    .bind(&u.first_name)
    .bind(&u.last_name)
    .bind(&u.display_name)
    .fetch_one(ex)
    .await?)
}

pub async fn find_by_email<'e>(ex: impl PgExecutor<'e>, email: &str) -> AppResult<Option<UserRecord>> {
    Ok(sqlx::query_as::<_, UserRecord>(&format!("SELECT {COLS} FROM users WHERE email = $1"))
        .bind(email)
        .fetch_optional(ex)
        .await?)
}

pub async fn find_by_id<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<UserRecord>> {
    Ok(sqlx::query_as::<_, UserRecord>(&format!("SELECT {COLS} FROM users WHERE id = $1"))
        .bind(id)
        .fetch_optional(ex)
        .await?)
}

pub async fn find_by_identity<'e>(
    ex: impl PgExecutor<'e>,
    provider: &str,
    provider_user_id: &str,
) -> AppResult<Option<UserRecord>> {
    Ok(sqlx::query_as::<_, UserRecord>(&format!(
        "SELECT {COLS} FROM users
         WHERE id = (SELECT user_id FROM user_identities WHERE provider = $1 AND provider_user_id = $2)"
    ))
    .bind(provider)
    .bind(provider_user_id)
    .fetch_optional(ex)
    .await?)
}

pub async fn insert_external_user<'e>(
    ex: impl PgExecutor<'e>,
    email: &str,
    first_name: &Option<String>,
    last_name: &Option<String>,
    display_name: &str,
) -> AppResult<UserRecord> {
    Ok(sqlx::query_as::<_, UserRecord>(&format!(
        "INSERT INTO users (email, password_hash, first_name, last_name, display_name, email_verified_at)
         VALUES ($1, NULL, $2, $3, $4, NOW())
         RETURNING {COLS}"
    ))
    .bind(email)
    .bind(first_name)
    .bind(last_name)
    .bind(display_name)
    .fetch_one(ex)
    .await?)
}

pub async fn link_identity<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    provider: &str,
    provider_user_id: &str,
    provider_email: &str,
    picture_url: Option<&str>,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO user_identities (user_id, provider, provider_user_id, provider_email, picture_url)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (user_id, provider) DO UPDATE SET
           provider_user_id = EXCLUDED.provider_user_id,
           provider_email = EXCLUDED.provider_email,
           picture_url = EXCLUDED.picture_url",
    )
    .bind(user_id)
    .bind(provider)
    .bind(provider_user_id)
    .bind(provider_email)
    .bind(picture_url)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn mark_email_verified<'e>(ex: impl PgExecutor<'e>, user_id: Uuid) -> AppResult<()> {
    sqlx::query(
        "UPDATE users SET email_verified_at = COALESCE(email_verified_at, NOW()), last_login_at = NOW() WHERE id = $1",
    )
    .bind(user_id)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn update_username<'e>(ex: impl PgExecutor<'e>, user_id: Uuid, username: &str) -> AppResult<()> {
    sqlx::query("UPDATE users SET username = $2 WHERE id = $1").bind(user_id).bind(username).execute(ex).await?;
    Ok(())
}

pub async fn roles_for_user<'e>(ex: impl PgExecutor<'e>, user_id: Uuid) -> AppResult<Vec<String>> {
    Ok(sqlx::query_scalar::<_, String>(
        "SELECT r.name FROM roles r JOIN user_roles ur ON ur.role_id = r.id
         WHERE ur.user_id = $1 ORDER BY r.name",
    )
    .bind(user_id)
    .fetch_all(ex)
    .await?)
}

pub async fn assign_role<'e>(ex: impl PgExecutor<'e>, user_id: Uuid, role: &str) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO user_roles (user_id, role_id)
         SELECT $1, id FROM roles WHERE name = $2
         ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(role)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn set_password_hash<'e>(ex: impl PgExecutor<'e>, user_id: Uuid, password_hash: &str) -> AppResult<()> {
    sqlx::query("UPDATE users SET password_hash = $2 WHERE id = $1")
        .bind(user_id)
        .bind(password_hash)
        .execute(ex)
        .await?;
    Ok(())
}

/// Active accounts that hold the administrator role.
pub async fn list_administrators<'e>(ex: impl PgExecutor<'e>) -> AppResult<Vec<UserRecord>> {
    Ok(sqlx::query_as::<_, UserRecord>(&format!(
        "SELECT {COLS} FROM users u
         WHERE u.status = 'active'
           AND EXISTS (
             SELECT 1 FROM user_roles ur
             JOIN roles r ON r.id = ur.role_id
             WHERE ur.user_id = u.id AND r.name = 'admin'
           )
         ORDER BY u.created_at ASC, u.email ASC"
    ))
    .fetch_all(ex)
    .await?)
}

pub async fn touch_last_login<'e>(ex: impl PgExecutor<'e>, user_id: Uuid) -> AppResult<()> {
    sqlx::query("UPDATE users SET last_login_at = NOW() WHERE id = $1").bind(user_id).execute(ex).await?;
    Ok(())
}

pub async fn learning_profile<'e>(ex: impl PgExecutor<'e>, user_id: Uuid) -> AppResult<Option<LearningProfile>> {
    let row = sqlx::query_as::<_, (Uuid, Uuid, bool, Vec<Uuid>)>(
        "SELECT p.user_id, p.grade_id, p.onboarding_completed,
                COALESCE(array_agg(s.subject_id) FILTER (WHERE s.subject_id IS NOT NULL), '{}') AS subject_ids
         FROM learner_profiles p
         LEFT JOIN learner_subjects s ON s.user_id = p.user_id
         WHERE p.user_id = $1
         GROUP BY p.user_id, p.grade_id, p.onboarding_completed",
    )
    .bind(user_id)
    .fetch_optional(ex)
    .await?;
    let Some((user_id, grade_id, onboarding_completed, subject_ids)) = row else { return Ok(None) };
    Ok(Some(LearningProfile { user_id, grade_id, subject_ids, onboarding_completed }))
}

pub async fn leaderboard<'e>(
    ex: impl PgExecutor<'e>,
    period: LeaderboardPeriod,
    limit: i64,
) -> AppResult<Vec<LeaderboardEntry>> {
    let query = match period {
        LeaderboardPeriod::Overall => {
            "SELECT username, total_xp
             FROM users
             WHERE status = 'active' AND username IS NOT NULL
             ORDER BY total_xp DESC, username ASC
             LIMIT $1"
        }
        LeaderboardPeriod::Today => {
            "SELECT u.username, SUM(x.amount)::bigint AS total_xp
             FROM users u
             JOIN xp_transactions x ON x.user_id = u.id
             WHERE u.status = 'active'
               AND u.username IS NOT NULL
               AND x.created_at >= date_trunc('day', NOW() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
             GROUP BY u.id, u.username
             ORDER BY total_xp DESC, u.username ASC
             LIMIT $1"
        }
        LeaderboardPeriod::ThisWeek => {
            "SELECT u.username, SUM(x.amount)::bigint AS total_xp
             FROM users u
             JOIN xp_transactions x ON x.user_id = u.id
             WHERE u.status = 'active'
               AND u.username IS NOT NULL
               AND x.created_at >= date_trunc('week', NOW() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
             GROUP BY u.id, u.username
             ORDER BY total_xp DESC, u.username ASC
             LIMIT $1"
        }
    };
    Ok(sqlx::query_as::<_, LeaderboardEntry>(query).bind(limit).fetch_all(ex).await?)
}

pub async fn save_learning_profile(
    conn: &mut PgConnection,
    user_id: Uuid,
    grade_id: Uuid,
    subject_ids: &[Uuid],
) -> AppResult<()> {
    let valid_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM grade_subjects
             WHERE grade_id = $1 AND subject_id = ANY($2) AND is_active = TRUE",
    )
    .bind(grade_id)
    .bind(subject_ids)
    .fetch_one(&mut *conn)
    .await?;
    if valid_count != subject_ids.len() as i64 {
        return Err(crate::error::AppError::validation("one or more subjects are not offered in this grade"));
    }
    sqlx::query(
        "INSERT INTO learner_profiles (user_id, grade_id, onboarding_completed)
         VALUES ($1, $2, TRUE)
         ON CONFLICT (user_id) DO UPDATE SET grade_id = EXCLUDED.grade_id, onboarding_completed = TRUE",
    )
    .bind(user_id)
    .bind(grade_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query("DELETE FROM learner_subjects WHERE user_id = $1").bind(user_id).execute(&mut *conn).await?;
    sqlx::query("INSERT INTO learner_subjects (user_id, subject_id) SELECT $1, unnest($2::uuid[])")
        .bind(user_id)
        .bind(subject_ids)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Add XP to a user's running total and recompute their level.
/// Locks the user row so concurrent awards cannot lose updates.
/// Returns `(total_before, total_after)`.
pub async fn apply_xp(conn: &mut PgConnection, user_id: Uuid, delta: i64) -> AppResult<(i64, i64)> {
    let before: i64 = sqlx::query_scalar("SELECT total_xp FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *conn)
        .await?;
    let after = before + delta;
    sqlx::query("UPDATE users SET total_xp = $2, current_level = $3 WHERE id = $1")
        .bind(user_id)
        .bind(after)
        .bind(level::level_for_xp(after))
        .execute(&mut *conn)
        .await?;
    Ok((before, after))
}

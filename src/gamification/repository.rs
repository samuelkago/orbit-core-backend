use sqlx::PgExecutor;
use uuid::Uuid;

use crate::error::AppResult;

/// Append an XP ledger row. Idempotent per (user, event_type, reference_id):
/// re-awarding the same event for the same attempt is silently ignored.
pub async fn record_xp<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    event_type: &str,
    reference_id: Uuid,
    amount: i32,
    description: &str,
) -> AppResult<bool> {
    let res = sqlx::query(
        "INSERT INTO xp_transactions (user_id, event_type, reference_id, amount, description)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (user_id, event_type, reference_id) WHERE reference_id IS NOT NULL DO NOTHING",
    )
    .bind(user_id)
    .bind(event_type)
    .bind(reference_id)
    .bind(amount)
    .bind(description)
    .execute(ex)
    .await?;
    Ok(res.rows_affected() == 1)
}

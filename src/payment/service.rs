use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    user::repository as user_repo,
};

const PREMIUM_AMOUNT: i64 = 500;
const PREMIUM_CURRENCY: &str = "KES";

#[derive(Debug)]
pub struct PaymentCheckout {
    pub access_code: String,
    pub reference: String,
    pub amount: i64,
    pub currency: String,
}

#[derive(Debug)]
pub struct PaymentConfirmation {
    pub reference: String,
    pub status: String,
    pub account_tier: String,
}

#[derive(Clone)]
pub struct PaymentService {
    pool: PgPool,
    secret_key: Option<String>,
    client: reqwest::Client,
}

#[derive(Serialize)]
struct InitializeRequest<'a> {
    email: &'a str,
    amount: String,
    currency: &'static str,
    reference: &'a str,
    metadata: serde_json::Value,
}

#[derive(Deserialize)]
struct PaystackResponse<T> {
    status: bool,
    message: String,
    data: T,
}

#[derive(Deserialize)]
struct InitializeData {
    access_code: String,
    reference: String,
}

#[derive(Deserialize, Serialize)]
struct VerifyData {
    status: String,
    reference: String,
    amount: i64,
    currency: String,
    paid_at: Option<DateTime<Utc>>,
}

impl PaymentService {
    pub fn new(pool: PgPool, secret_key: Option<String>) -> Self {
        Self { pool, secret_key, client: reqwest::Client::new() }
    }

    pub async fn initialize_premium(&self, user_id: Uuid) -> AppResult<PaymentCheckout> {
        let secret = self.secret()?;
        let user = user_repo::find_by_id(&self.pool, user_id).await?.ok_or(AppError::NotFound("user"))?;
        if user.account_tier == "premium" {
            return Err(AppError::Conflict("this account is already premium".into()));
        }
        let reference = format!("orbit-{}-{}", user_id.simple(), Uuid::new_v4().simple());
        sqlx::query("INSERT INTO payments (user_id, reference, amount, currency) VALUES ($1, $2, $3, $4)")
            .bind(user_id)
            .bind(&reference)
            .bind(PREMIUM_AMOUNT)
            .bind(PREMIUM_CURRENCY)
            .execute(&self.pool)
            .await?;
        let body = InitializeRequest {
            email: &user.email,
            amount: PREMIUM_AMOUNT.to_string(),
            currency: PREMIUM_CURRENCY,
            reference: &reference,
            metadata: serde_json::json!({"user_id": user_id, "product": "orbit_premium"}),
        };
        let response = self
            .client
            .post("https://api.paystack.co/transaction/initialize")
            .bearer_auth(secret)
            .json(&body)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("Paystack initialization failed: {e}")))?
            .error_for_status()
            .map_err(|e| AppError::Internal(format!("Paystack initialization failed: {e}")))?
            .json::<PaystackResponse<InitializeData>>()
            .await
            .map_err(|e| AppError::Internal(format!("invalid Paystack response: {e}")))?;
        if !response.status || response.data.reference != reference {
            return Err(AppError::Internal(format!("Paystack rejected transaction: {}", response.message)));
        }
        sqlx::query("UPDATE payments SET access_code = $2, status = 'pending' WHERE reference = $1")
            .bind(&reference)
            .bind(&response.data.access_code)
            .execute(&self.pool)
            .await?;
        Ok(PaymentCheckout {
            access_code: response.data.access_code,
            reference,
            amount: PREMIUM_AMOUNT,
            currency: PREMIUM_CURRENCY.into(),
        })
    }

    pub async fn verify_premium(&self, user_id: Uuid, reference: &str) -> AppResult<PaymentConfirmation> {
        let secret = self.secret()?;
        let payment: Option<(i64, String, String)> =
            sqlx::query_as("SELECT amount, currency, status FROM payments WHERE user_id = $1 AND reference = $2")
                .bind(user_id)
                .bind(reference)
                .fetch_optional(&self.pool)
                .await?;
        let Some((expected_amount, expected_currency, local_status)) = payment else {
            return Err(AppError::NotFound("payment"));
        };
        if local_status == "success" {
            return Ok(PaymentConfirmation {
                reference: reference.into(),
                status: "success".into(),
                account_tier: "premium".into(),
            });
        }
        let url = format!("https://api.paystack.co/transaction/verify/{reference}");
        let response = self
            .client
            .get(url)
            .bearer_auth(secret)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("Paystack verification failed: {e}")))?
            .error_for_status()
            .map_err(|e| AppError::Internal(format!("Paystack verification failed: {e}")))?
            .json::<PaystackResponse<VerifyData>>()
            .await
            .map_err(|e| AppError::Internal(format!("invalid Paystack verification response: {e}")))?;
        let data = response.data;
        let valid = response.status
            && data.status == "success"
            && data.reference == reference
            && data.amount == expected_amount
            && data.currency == expected_currency;
        if valid {
            let mut tx = self.pool.begin().await?;
            sqlx::query("UPDATE payments SET status = 'success', paid_at = COALESCE($2::timestamptz, NOW()), provider_response = $3 WHERE user_id = $1 AND reference = $4 AND status <> 'success'")
                .bind(user_id).bind(&data.paid_at).bind(serde_json::to_value(&data).ok()).bind(reference).execute(&mut *tx).await?;
            sqlx::query("UPDATE users SET account_tier = 'premium' WHERE id = $1")
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            return Ok(PaymentConfirmation {
                reference: reference.into(),
                status: "success".into(),
                account_tier: "premium".into(),
            });
        }
        let status = data.status.clone();
        if matches!(status.as_str(), "failed" | "abandoned") {
            sqlx::query(
                "UPDATE payments SET status = $2, provider_response = $3 WHERE user_id = $1 AND reference = $4",
            )
            .bind(user_id)
            .bind(&status)
            .bind(serde_json::to_value(&data).ok())
            .bind(reference)
            .execute(&self.pool)
            .await?;
        }
        Ok(PaymentConfirmation { reference: reference.into(), status, account_tier: "free".into() })
    }

    fn secret(&self) -> AppResult<&str> {
        self.secret_key.as_deref().ok_or_else(|| AppError::Internal("Paystack is not configured".into()))
    }
}

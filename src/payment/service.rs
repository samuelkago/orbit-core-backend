use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha512;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    user::repository as user_repo,
};

const SUBSCRIPTION_CURRENCY: &str = "KES";

fn subscription_details(plan: &str) -> AppResult<(&'static str, &'static str, i64)> {
    match plan {
        "quiz" => Ok(("quiz", "quiz_subscription", 19_900)),
        "quiz_resources" => Ok(("quiz_resources", "quiz_resources_subscription", 29_900)),
        "premium" => Ok(("premium", "premium_subscription", 59_900)),
        _ => Err(AppError::validation("plan must be quiz, quiz_resources, or premium")),
    }
}

fn tier_for_product(product_type: &str) -> AppResult<&'static str> {
    match product_type {
        "quiz_subscription" => Ok("quiz"),
        "quiz_resources_subscription" => Ok("quiz_resources"),
        "premium_subscription" => Ok("premium"),
        _ => Err(AppError::validation("payment is not a subscription")),
    }
}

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
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug)]
pub struct SubscriptionStatus {
    pub account_tier: String,
    pub active: bool,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug)]
pub struct ResourcePaymentConfirmation {
    pub reference: String,
    pub status: String,
    pub resource_id: Uuid,
    pub has_access: bool,
    pub download_url: Option<String>,
}

#[derive(Clone)]
pub struct PaymentService {
    pool: PgPool,
    secret_key: Option<String>,
    callback_url: String,
    client: reqwest::Client,
}

#[derive(Serialize)]
struct InitializeRequest<'a> {
    email: &'a str,
    amount: String,
    currency: &'static str,
    reference: &'a str,
    metadata: serde_json::Value,
    callback_url: &'a str,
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
    pub fn new(pool: PgPool, secret_key: Option<String>, callback_url: String) -> Self {
        Self { pool, secret_key, callback_url, client: reqwest::Client::new() }
    }

    pub async fn initialize_premium(&self, user_id: Uuid) -> AppResult<PaymentCheckout> {
        self.initialize_subscription(user_id, "quiz").await
    }

    pub async fn initialize_subscription(&self, user_id: Uuid, plan: &str) -> AppResult<PaymentCheckout> {
        let secret = self.secret()?;
        let user = user_repo::find_by_id(&self.pool, user_id).await?.ok_or(AppError::NotFound("user"))?;
        let (tier, product_type, amount) = subscription_details(plan)?;
        let reference = format!("orbit-{}-{}", user_id.simple(), Uuid::new_v4().simple());
        sqlx::query(
            "INSERT INTO payments (user_id, reference, amount, currency, product_type) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(user_id)
        .bind(&reference)
        .bind(amount)
        .bind(SUBSCRIPTION_CURRENCY)
        .bind(product_type)
        .execute(&self.pool)
        .await?;
        let body = InitializeRequest {
            email: &user.email,
            amount: amount.to_string(),
            currency: SUBSCRIPTION_CURRENCY,
            reference: &reference,
            metadata: serde_json::json!({"user_id": user_id, "product": product_type, "plan": tier, "billing_period": "monthly"}),
            callback_url: &self.callback_url,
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
            amount,
            currency: SUBSCRIPTION_CURRENCY.into(),
        })
    }

    pub async fn initialize_resource(
        &self,
        user_id: Option<Uuid>,
        buyer_email: &str,
        resource_id: Uuid,
    ) -> AppResult<PaymentCheckout> {
        let secret = self.secret()?;
        let buyer_email = crate::validation::email(buyer_email)?;
        let resource: Option<(i64, String, String)> = sqlx::query_as(
            "SELECT price_amount, currency, source_title FROM learning_resources WHERE id = $1 AND is_published = TRUE",
        )
        .bind(resource_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some((amount, currency, title)) = resource else {
            return Err(AppError::NotFound("resource"));
        };
        if amount <= 0 {
            return Err(AppError::Validation("free resources do not require payment".into()));
        }
        if currency != "KES" {
            return Err(AppError::Validation("Paystack resource checkout currently supports KES only".into()));
        }
        let reference = format!("orbit-resource-{}", Uuid::new_v4().simple());
        sqlx::query("INSERT INTO payments (user_id, buyer_email, reference, amount, currency, product_type, resource_id) VALUES ($1,$2,$3,$4,$5,'learning_resource',$6)")
            .bind(user_id).bind(&buyer_email).bind(&reference).bind(amount).bind(&currency).bind(resource_id).execute(&self.pool).await?;
        let body = InitializeRequest {
            email: &buyer_email,
            amount: amount.to_string(),
            currency: "KES",
            reference: &reference,
            metadata: serde_json::json!({"product": "learning_resource", "resource_id": resource_id, "title": title}),
            callback_url: &self.callback_url,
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
        Ok(PaymentCheckout { access_code: response.data.access_code, reference, amount, currency })
    }

    /// Find an already completed purchase without creating another Paystack transaction.
    pub async fn completed_resource_purchase(
        &self,
        buyer_email: &str,
        resource_id: Uuid,
    ) -> AppResult<Option<ResourcePaymentConfirmation>> {
        let buyer_email = crate::validation::email(buyer_email)?;
        let reference: Option<String> = sqlx::query_scalar(
            "SELECT reference FROM payments
             WHERE resource_id=$1 AND product_type='learning_resource' AND status='success'
               AND lower(buyer_email)=lower($2)
             ORDER BY paid_at DESC NULLS LAST, created_at DESC
             LIMIT 1",
        )
        .bind(resource_id)
        .bind(buyer_email)
        .fetch_optional(&self.pool)
        .await?;
        Ok(reference.map(|reference| ResourcePaymentConfirmation {
            reference,
            status: "success".into(),
            resource_id,
            has_access: true,
            download_url: None,
        }))
    }

    pub async fn verify_resource(
        &self,
        reference: &str,
        buyer_email: Option<&str>,
    ) -> AppResult<ResourcePaymentConfirmation> {
        let secret = self.secret()?;
        let payment: Option<(Uuid, Option<Uuid>, Uuid, i64, String, String, Option<String>)> = sqlx::query_as(
            "SELECT id, user_id, resource_id, amount, currency, status, buyer_email FROM payments WHERE reference = $1 AND product_type = 'learning_resource'",
        ).bind(reference).fetch_optional(&self.pool).await?;
        let Some((payment_id, user_id, resource_id, expected_amount, expected_currency, local_status, stored_email)) =
            payment
        else {
            return Err(AppError::NotFound("payment"));
        };
        if let Some(expected_email) = buyer_email {
            if stored_email.as_deref().is_none_or(|email| !email.eq_ignore_ascii_case(expected_email.trim())) {
                return Err(AppError::NotFound("payment"));
            }
        }
        if local_status == "success" {
            if let Some(user_id) = user_id {
                crate::resource::repository::grant_access(&self.pool, user_id, resource_id, Some(payment_id)).await?;
            }
            return Ok(ResourcePaymentConfirmation {
                reference: reference.into(),
                status: "success".into(),
                resource_id,
                has_access: true,
                download_url: None,
            });
        }
        let response = self
            .client
            .get(format!("https://api.paystack.co/transaction/verify/{reference}"))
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
            let current: String = sqlx::query_scalar("SELECT status FROM payments WHERE id = $1 FOR UPDATE")
                .bind(payment_id)
                .fetch_one(&mut *tx)
                .await?;
            if current != "success" {
                sqlx::query("UPDATE payments SET status='success', paid_at=COALESCE($2::timestamptz,NOW()), provider_response=$3 WHERE id=$1")
                    .bind(payment_id).bind(data.paid_at).bind(serde_json::to_value(&data).ok()).execute(&mut *tx).await?;
                if let Some(user_id) = user_id {
                    crate::resource::repository::grant_access(&mut *tx, user_id, resource_id, Some(payment_id)).await?;
                }
            }
            tx.commit().await?;
            return Ok(ResourcePaymentConfirmation {
                reference: reference.into(),
                status: "success".into(),
                resource_id,
                has_access: true,
                download_url: None,
            });
        }
        if matches!(data.status.as_str(), "failed" | "abandoned") {
            sqlx::query("UPDATE payments SET status=$2, provider_response=$3 WHERE id=$1")
                .bind(payment_id)
                .bind(&data.status)
                .bind(serde_json::to_value(&data).ok())
                .execute(&self.pool)
                .await?;
        }
        Ok(ResourcePaymentConfirmation {
            reference: reference.into(),
            status: data.status,
            resource_id,
            has_access: false,
            download_url: None,
        })
    }

    pub async fn verify_premium(&self, user_id: Uuid, reference: &str) -> AppResult<PaymentConfirmation> {
        let secret = self.secret()?;
        let payment: Option<(i64, String, String, String)> = sqlx::query_as(
            "SELECT amount, currency, status, product_type FROM payments WHERE user_id = $1 AND reference = $2",
        )
        .bind(user_id)
        .bind(reference)
        .fetch_optional(&self.pool)
        .await?;
        let Some((expected_amount, expected_currency, local_status, product_type)) = payment else {
            return Err(AppError::NotFound("payment"));
        };
        let account_tier = tier_for_product(&product_type)?;
        if local_status == "success" {
            let expires_at =
                sqlx::query_scalar("SELECT subscription_ends_at FROM payments WHERE user_id = $1 AND reference = $2")
                    .bind(user_id)
                    .bind(reference)
                    .fetch_optional(&self.pool)
                    .await?
                    .flatten();
            return Ok(PaymentConfirmation {
                reference: reference.into(),
                status: "success".into(),
                account_tier: account_tier.into(),
                expires_at,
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
            let locked: (String, Option<DateTime<Utc>>) = sqlx::query_as(
                "SELECT status, subscription_ends_at FROM payments WHERE user_id = $1 AND reference = $2 FOR UPDATE",
            )
            .bind(user_id)
            .bind(reference)
            .fetch_one(&mut *tx)
            .await?;
            if locked.0 == "success" {
                tx.commit().await?;
                return Ok(PaymentConfirmation {
                    reference: reference.into(),
                    status: "success".into(),
                    account_tier: account_tier.into(),
                    expires_at: locked.1,
                });
            }
            let expires_at: DateTime<Utc> = sqlx::query_scalar(
                "UPDATE users
                 SET account_tier = $2,
                     premium_expires_at = GREATEST(COALESCE(premium_expires_at, NOW()), NOW()) + INTERVAL '1 month'
                 WHERE id = $1
                 RETURNING premium_expires_at",
            )
            .bind(user_id)
            .bind(account_tier)
            .fetch_one(&mut *tx)
            .await?;
            sqlx::query("UPDATE payments SET status = 'success', paid_at = COALESCE($2::timestamptz, NOW()), provider_response = $3, subscription_starts_at = NOW(), subscription_ends_at = $5 WHERE user_id = $1 AND reference = $4 AND status <> 'success'")
                .bind(user_id)
                .bind(data.paid_at)
                .bind(serde_json::to_value(&data).ok())
                .bind(reference)
                .bind(expires_at)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            return Ok(PaymentConfirmation {
                reference: reference.into(),
                status: "success".into(),
                account_tier: account_tier.into(),
                expires_at: Some(expires_at),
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
        Ok(PaymentConfirmation { reference: reference.into(), status, account_tier: "free".into(), expires_at: None })
    }

    pub async fn subscription_status(&self, user_id: Uuid) -> AppResult<SubscriptionStatus> {
        let subscription: Option<(String, Option<DateTime<Utc>>)> =
            sqlx::query_as("SELECT account_tier, premium_expires_at FROM users WHERE id = $1")
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await?;
        let (stored_tier, expires_at) = subscription.unwrap_or_else(|| ("free".into(), None));
        let active = expires_at.is_some_and(|expiry| expiry > Utc::now());
        Ok(SubscriptionStatus { account_tier: if active { stored_tier } else { "free".into() }, active, expires_at })
    }

    /// Verify a transaction located by its unguessable provider reference. Used by
    /// Paystack's server callback and webhook; the provider API remains the source of truth.
    pub async fn verify_reference(&self, reference: &str) -> AppResult<PaymentConfirmation> {
        let payment: Option<(Option<Uuid>, String)> =
            sqlx::query_as("SELECT user_id, product_type FROM payments WHERE reference = $1")
                .bind(reference)
                .fetch_optional(&self.pool)
                .await?;
        let (user_id, product_type) = payment.ok_or(AppError::NotFound("payment"))?;
        if product_type == "learning_resource" {
            let result = self.verify_resource(reference, None).await?;
            Ok(PaymentConfirmation {
                reference: result.reference,
                status: result.status,
                account_tier: "resource".into(),
                expires_at: None,
            })
        } else {
            self.verify_premium(
                user_id.ok_or_else(|| AppError::Internal("subscription payment has no user".into()))?,
                reference,
            )
            .await
        }
    }

    /// Paystack signs the exact raw request body with HMAC-SHA512 using the secret key.
    pub fn valid_webhook_signature(&self, body: &[u8], signature: &str) -> AppResult<bool> {
        let secret = self.secret()?;
        let Ok(signature) = hex::decode(signature) else { return Ok(false) };
        let mut mac = Hmac::<Sha512>::new_from_slice(secret.as_bytes())
            .map_err(|_| AppError::Internal("invalid Paystack secret".into()))?;
        mac.update(body);
        Ok(mac.verify_slice(&signature).is_ok())
    }

    fn secret(&self) -> AppResult<&str> {
        self.secret_key.as_deref().ok_or_else(|| AppError::Internal("Paystack is not configured".into()))
    }
}

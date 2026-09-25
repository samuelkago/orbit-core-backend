use std::time::Duration;

use reqwest::Client;
use serde::Serialize;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

#[derive(Clone)]
pub struct EmailService {
    client: Client,
    config: Option<FerryConfig>,
}

#[derive(Clone)]
struct FerryConfig {
    endpoint: String,
    api_key: String,
    from: String,
}

#[derive(Serialize)]
struct FerryEmail<'a> {
    from: &'a str,
    to: &'a str,
    template_slug: &'static str,
    data: WelcomeData<'a>,
    idempotency_key: String,
}

#[derive(Serialize)]
struct WelcomeData<'a> {
    first_name: &'a str,
}

#[derive(Debug, Clone)]
pub struct ResourcePurchaseEmail {
    pub to: String,
    pub resource_title: String,
    pub subject: String,
    pub order_id: String,
    pub purchase_date: String,
    pub link_expiry: String,
    pub payment_method: String,
    pub amount_paid: String,
    pub grade_level: String,
    pub download_url: String,
}

#[derive(Debug, Clone)]
pub struct AdminOtpEmail {
    pub to: String,
    pub otp_code: String,
    pub expiry_minutes: String,
    pub request_time: String,
    pub request_ip: String,
    pub request_device: String,
    pub challenge_id: Uuid,
}

#[derive(Serialize)]
struct ResourcePurchaseData<'a> {
    resource_title: &'a str,
    subject: &'a str,
    order_id: &'a str,
    purchase_date: &'a str,
    link_expiry: &'a str,
    payment_method: &'a str,
    amount_paid: &'a str,
    grade_level: &'a str,
    download_url: &'a str,
}

impl EmailService {
    pub fn new(base_url: Option<String>, api_key: Option<String>, from: String) -> Self {
        let config = base_url.zip(api_key).map(|(base_url, api_key)| FerryConfig {
            endpoint: format!("{}/v1/emails", base_url.trim_end_matches('/')),
            api_key,
            from,
        });
        let client =
            Client::builder().timeout(Duration::from_secs(10)).build().expect("reqwest client configuration is valid");
        Self { client, config }
    }

    pub async fn send_welcome(&self, user_id: Uuid, to: &str, name: &str) -> AppResult<()> {
        let Some(config) = &self.config else { return Ok(()) };
        let payload = FerryEmail {
            from: &config.from,
            to,
            template_slug: "orbit-welcome-email-v1",
            data: WelcomeData { first_name: name },
            idempotency_key: format!("orbit-welcome-{user_id}"),
        };
        self.client
            .post(&config.endpoint)
            .header("X-API-Key", &config.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|error| AppError::Internal(format!("Ferry welcome email request failed: {error}")))?
            .error_for_status()
            .map_err(|error| AppError::Internal(format!("Ferry welcome email was rejected: {error}")))?;
        Ok(())
    }

    pub async fn send_resource_purchase(&self, purchase: &ResourcePurchaseEmail) -> AppResult<()> {
        let Some(config) = &self.config else { return Ok(()) };
        let payload = serde_json::json!({
            "from": config.from,
            "to": purchase.to,
            "template_slug": "resource-purchase-magic-link",
            "data": ResourcePurchaseData {
                resource_title: &purchase.resource_title,
                subject: &purchase.subject,
                order_id: &purchase.order_id,
                purchase_date: &purchase.purchase_date,
                link_expiry: &purchase.link_expiry,
                payment_method: &purchase.payment_method,
                amount_paid: &purchase.amount_paid,
                grade_level: &purchase.grade_level,
                download_url: &purchase.download_url,
            },
            "idempotency_key": format!("orbit-resource-purchase-{}", purchase.order_id),
        });
        self.client
            .post(&config.endpoint)
            .header("X-API-Key", &config.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|error| AppError::Internal(format!("Ferry purchase email request failed: {error}")))?
            .error_for_status()
            .map_err(|error| AppError::Internal(format!("Ferry purchase email was rejected: {error}")))?;
        Ok(())
    }

    pub async fn send_admin_otp(&self, otp: &AdminOtpEmail) -> AppResult<()> {
        let Some(config) = &self.config else {
            return Err(AppError::Internal("Ferry email is required for admin OTP authentication".into()));
        };
        let payload = serde_json::json!({
            "from": config.from,
            "to": otp.to,
            "template_slug": "orbit-admin-otp",
            "data": {
                "otp_code": otp.otp_code,
                "expiry_minutes": otp.expiry_minutes,
                "request_time": otp.request_time,
                "request_ip": otp.request_ip,
                "request_device": otp.request_device,
            },
            "idempotency_key": format!("orbit-admin-otp-{}", otp.challenge_id),
        });
        self.client
            .post(&config.endpoint)
            .header("X-API-Key", &config.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|error| AppError::Internal(format!("Ferry admin OTP request failed: {error}")))?
            .error_for_status()
            .map_err(|error| AppError::Internal(format!("Ferry admin OTP was rejected: {error}")))?;
        Ok(())
    }
}

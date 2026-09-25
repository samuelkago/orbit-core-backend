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

impl EmailService {
    pub fn new(base_url: Option<String>, api_key: Option<String>, from: String) -> Self {
        let config = base_url.zip(api_key).map(|(base_url, api_key)| FerryConfig {
            endpoint: format!("{}/api/ferry/v1/emails", base_url.trim_end_matches('/')),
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
}

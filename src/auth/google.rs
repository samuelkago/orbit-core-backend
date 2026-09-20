use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use jsonwebtoken::{decode, decode_header, jwk::JwkSet, Algorithm, DecodingKey, Validation};
use serde::Deserialize;
use tokio::sync::RwLock;

use crate::error::{AppError, AppResult};

const GOOGLE_JWKS_URL: &str = "https://www.googleapis.com/oauth2/v3/certs";
const KEY_CACHE_TTL: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Clone)]
pub struct GoogleIdentity {
    pub subject: String,
    pub email: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub display_name: Option<String>,
    pub picture_url: Option<String>,
    pub email_is_authoritative: bool,
}

#[derive(Debug, Deserialize)]
struct GoogleClaims {
    sub: String,
    email: String,
    email_verified: bool,
    given_name: Option<String>,
    family_name: Option<String>,
    name: Option<String>,
    picture: Option<String>,
    hd: Option<String>,
    exp: usize,
    aud: String,
    iss: String,
}

#[derive(Clone)]
pub struct GoogleTokenVerifier {
    client_id: String,
    client: reqwest::Client,
    keys: Arc<RwLock<Option<(Instant, JwkSet)>>>,
}

impl GoogleTokenVerifier {
    pub fn new(client_id: String) -> Self {
        Self { client_id, client: reqwest::Client::new(), keys: Arc::new(RwLock::new(None)) }
    }

    pub async fn verify(&self, token: &str) -> AppResult<GoogleIdentity> {
        let header = decode_header(token).map_err(|_| invalid_token())?;
        if header.alg != Algorithm::RS256 {
            return Err(invalid_token());
        }
        let kid = header.kid.ok_or_else(invalid_token)?;
        let mut keys = self.keys(false).await?;
        if keys.find(&kid).is_none() {
            keys = self.keys(true).await?;
        }
        let jwk = keys.find(&kid).ok_or_else(invalid_token)?;
        let key = DecodingKey::from_jwk(jwk).map_err(|_| invalid_token())?;
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_audience(&[&self.client_id]);
        validation.set_issuer(&["accounts.google.com", "https://accounts.google.com"]);
        validation.set_required_spec_claims(&["exp", "aud", "iss", "sub"]);
        let claims = decode::<GoogleClaims>(token, &key, &validation).map_err(|_| invalid_token())?.claims;
        if !claims.email_verified || claims.sub.is_empty() {
            return Err(AppError::Unauthenticated("Google email is not verified".into()));
        }
        let _ = (claims.exp, claims.aud, claims.iss);
        let email_is_authoritative = claims.email.to_ascii_lowercase().ends_with("@gmail.com") || claims.hd.is_some();
        Ok(GoogleIdentity {
            subject: claims.sub,
            email: claims.email,
            first_name: claims.given_name,
            last_name: claims.family_name,
            display_name: claims.name,
            picture_url: claims.picture,
            email_is_authoritative,
        })
    }

    async fn keys(&self, force_refresh: bool) -> AppResult<JwkSet> {
        if !force_refresh {
            if let Some((fetched_at, keys)) = &*self.keys.read().await {
                if fetched_at.elapsed() < KEY_CACHE_TTL {
                    return Ok(keys.clone());
                }
            }
        }
        let keys = self
            .client
            .get(GOOGLE_JWKS_URL)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("could not fetch Google signing keys: {e}")))?
            .error_for_status()
            .map_err(|e| AppError::Internal(format!("Google signing keys request failed: {e}")))?
            .json::<JwkSet>()
            .await
            .map_err(|e| AppError::Internal(format!("invalid Google signing keys response: {e}")))?;
        *self.keys.write().await = Some((Instant::now(), keys.clone()));
        Ok(keys)
    }
}

fn invalid_token() -> AppError {
    AppError::Unauthenticated("invalid or expired Google credential".into())
}

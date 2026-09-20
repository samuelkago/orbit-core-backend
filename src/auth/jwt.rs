//! Stateless JWT access + refresh tokens (HS256).
//!
//! * Access token  - short lived (default 15 min), carries the user's roles.
//! * Refresh token - long lived (default 30 days), exchanged for a new pair.
//!
//! Trade-off (documented in docs/system-design.md): tokens are stateless, so `logout`
//! cannot revoke them server-side. Add a refresh-token table when you need that.

use chrono::Utc;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TokenKind {
    Access,
    Refresh,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid,
    pub roles: Vec<String>,
    pub kind: TokenKind,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Debug, Clone)]
pub struct TokenPair {
    pub access_token: String,
    pub refresh_token: String,
    pub access_expires_in: i64,
}

#[derive(Clone)]
pub struct JwtService {
    encoding: EncodingKey,
    decoding: DecodingKey,
    access_ttl: i64,
    refresh_ttl: i64,
}

impl JwtService {
    pub fn new(secret: &str, access_ttl_secs: i64, refresh_ttl_secs: i64) -> Self {
        Self {
            encoding: EncodingKey::from_secret(secret.as_bytes()),
            decoding: DecodingKey::from_secret(secret.as_bytes()),
            access_ttl: access_ttl_secs,
            refresh_ttl: refresh_ttl_secs,
        }
    }

    pub fn issue_pair(&self, user_id: Uuid, roles: &[String]) -> AppResult<TokenPair> {
        Ok(TokenPair {
            access_token: self.issue(user_id, roles, TokenKind::Access, self.access_ttl)?,
            refresh_token: self.issue(user_id, roles, TokenKind::Refresh, self.refresh_ttl)?,
            access_expires_in: self.access_ttl,
        })
    }

    fn issue(&self, user_id: Uuid, roles: &[String], kind: TokenKind, ttl: i64) -> AppResult<String> {
        let now = Utc::now().timestamp();
        let claims = Claims { sub: user_id, roles: roles.to_vec(), kind, iat: now, exp: now + ttl };
        encode(&Header::new(Algorithm::HS256), &claims, &self.encoding)
            .map_err(|e| AppError::Internal(format!("could not sign token: {e}")))
    }

    /// Verify signature + expiry and that the token is of the expected kind.
    pub fn verify(&self, token: &str, expected: TokenKind) -> AppResult<Claims> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.leeway = 5;
        validation.set_required_spec_claims(&["exp", "sub"]);

        let data = decode::<Claims>(token, &self.decoding, &validation)
            .map_err(|_| AppError::Unauthenticated("invalid or expired token".into()))?;

        if data.claims.kind != expected {
            return Err(AppError::Unauthenticated("wrong token type".into()));
        }
        Ok(data.claims)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svc() -> JwtService {
        JwtService::new("0123456789abcdef0123456789abcdef", 900, 3600)
    }

    #[test]
    fn access_token_roundtrip() {
        let id = Uuid::new_v4();
        let pair = svc().issue_pair(id, &["learner".into()]).unwrap();
        let claims = svc().verify(&pair.access_token, TokenKind::Access).unwrap();
        assert_eq!(claims.sub, id);
        assert_eq!(claims.roles, vec!["learner"]);
    }

    #[test]
    fn refresh_token_cannot_be_used_as_access_token() {
        let pair = svc().issue_pair(Uuid::new_v4(), &[]).unwrap();
        assert!(svc().verify(&pair.refresh_token, TokenKind::Access).is_err());
        assert!(svc().verify(&pair.access_token, TokenKind::Refresh).is_err());
    }

    #[test]
    fn tampered_or_foreign_tokens_rejected() {
        let pair = svc().issue_pair(Uuid::new_v4(), &[]).unwrap();
        let other = JwtService::new("ffffffffffffffffffffffffffffffff", 900, 3600);
        assert!(other.verify(&pair.access_token, TokenKind::Access).is_err());
        assert!(svc().verify("not.a.jwt", TokenKind::Access).is_err());
    }

    #[test]
    fn expired_token_rejected() {
        let expired = JwtService::new("0123456789abcdef0123456789abcdef", -60, -60);
        let pair = expired.issue_pair(Uuid::new_v4(), &[]).unwrap();
        assert!(svc().verify(&pair.access_token, TokenKind::Access).is_err());
    }
}

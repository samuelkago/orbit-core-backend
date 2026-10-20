use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use rand::Rng;
use sqlx::PgPool;
use tokio::sync::OnceCell;
use uuid::Uuid;

use super::{
    model::{LeaderboardEntry, LeaderboardPeriod, LearningProfile, NewUser, RegisterCmd, UserRecord},
    repository,
};
use crate::{
    auth::{
        context::{RequestMetadata, ROLE_ADMIN, ROLE_LEARNER},
        google::GoogleTokenVerifier,
        jwt::{JwtService, TokenKind, TokenPair},
        password,
    },
    email::{AdminOtpEmail, EmailService},
    error::{AppError, AppResult},
    validation,
};

const INVALID_CREDENTIALS: &str = "invalid email or password";

pub struct AuthResult {
    pub tokens: TokenPair,
    pub user: UserRecord,
    pub roles: Vec<String>,
}

pub struct AdminOtpChallenge {
    pub challenge_id: Uuid,
    pub expires_in: i32,
    pub masked_email: String,
}

#[derive(Clone)]
pub struct UserService {
    pool: PgPool,
    jwt: JwtService,
    /// Hash verified when the email is unknown, so "no such user" and "wrong
    /// password" take the same time (mitigates user enumeration by timing).
    dummy_hash: Arc<OnceCell<String>>,
    google: Option<GoogleTokenVerifier>,
    email: EmailService,
}

impl UserService {
    pub fn new(pool: PgPool, jwt: JwtService, google_client_id: Option<String>, email: EmailService) -> Self {
        Self {
            pool,
            jwt,
            dummy_hash: Arc::new(OnceCell::new()),
            google: google_client_id.map(GoogleTokenVerifier::new),
            email,
        }
    }

    pub async fn register(&self, cmd: RegisterCmd) -> AppResult<AuthResult> {
        let email = validation::email(&cmd.email)?;
        password::validate_password_policy(&cmd.password)?;
        let username = cmd.username.as_deref().map(validation::username).transpose()?;
        let first_name = validation::optional_text("firstName", cmd.first_name.as_deref(), 100)?;
        let last_name = validation::optional_text("lastName", cmd.last_name.as_deref(), 100)?;

        let display_name = derive_display_name(&first_name, &last_name, &username, &email);
        let password_hash = password::hash_password(cmd.password).await?;

        let mut tx = self.pool.begin().await?;
        let user = repository::insert_user(
            &mut *tx,
            &NewUser { email, username, password_hash, first_name, last_name, display_name },
        )
        .await
        .map_err(|e| match e {
            AppError::Conflict(_) => AppError::Conflict("email or username is already in use".into()),
            other => other,
        })?;
        repository::assign_role(&mut *tx, user.id, ROLE_LEARNER).await?;
        tx.commit().await?;

        self.send_welcome(&user);

        let roles = vec![ROLE_LEARNER.to_string()];
        let tokens = self.jwt.issue_pair(user.id, &roles)?;
        Ok(AuthResult { tokens, user, roles })
    }

    pub async fn login(&self, email: &str, password_plain: &str) -> AppResult<AuthResult> {
        let email = email.trim().to_lowercase();
        let user = repository::find_by_email(&self.pool, &email).await?;

        let Some(user) = user else {
            let dummy = self.dummy_hash().await?;
            let _ = password::verify_password(password_plain.to_string(), dummy).await?;
            return Err(AppError::Unauthenticated(INVALID_CREDENTIALS.into()));
        };

        let Some(password_hash) = user.password_hash.clone() else {
            let dummy = self.dummy_hash().await?;
            let _ = password::verify_password(password_plain.to_string(), dummy).await?;
            return Err(AppError::Unauthenticated(INVALID_CREDENTIALS.into()));
        };
        if !password::verify_password(password_plain.to_string(), password_hash).await? {
            return Err(AppError::Unauthenticated(INVALID_CREDENTIALS.into()));
        }
        if user.status != "active" {
            return Err(AppError::Forbidden("this account is not active".into()));
        }

        repository::touch_last_login(&self.pool, user.id).await?;
        let roles = repository::roles_for_user(&self.pool, user.id).await?;
        let tokens = self.jwt.issue_pair(user.id, &roles)?;
        Ok(AuthResult { tokens, user, roles })
    }

    pub async fn begin_admin_login(
        &self,
        email: &str,
        password_plain: &str,
        metadata: RequestMetadata,
    ) -> AppResult<AdminOtpChallenge> {
        let authenticated = self.login(email, password_plain).await?;
        if !authenticated.roles.iter().any(|role| role == ROLE_ADMIN) {
            return Err(AppError::Forbidden("admin role required".into()));
        }

        const EXPIRY_MINUTES: i64 = 10;
        const MAX_REQUESTS_PER_15_MINUTES: i64 = 5;
        let recent_requests: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM admin_otp_challenges
             WHERE user_id=$1 AND created_at > NOW() - INTERVAL '15 minutes'",
        )
        .bind(authenticated.user.id)
        .fetch_one(&self.pool)
        .await?;
        if recent_requests >= MAX_REQUESTS_PER_15_MINUTES {
            return Err(AppError::LimitReached("too many verification codes requested; try again later".into()));
        }

        // A newly requested code replaces every older outstanding code for this admin.
        sqlx::query(
            "UPDATE admin_otp_challenges SET consumed_at=NOW()
             WHERE user_id=$1 AND consumed_at IS NULL",
        )
        .bind(authenticated.user.id)
        .execute(&self.pool)
        .await?;

        let challenge_id = Uuid::new_v4();
        let otp_code = format!("{:06}", rand::rng().random_range(0..1_000_000_u32));
        let code_hash = password::hash_password(otp_code.clone()).await?;
        let expires_at = Utc::now() + Duration::minutes(EXPIRY_MINUTES);
        sqlx::query("INSERT INTO admin_otp_challenges (id,user_id,code_hash,expires_at) VALUES ($1,$2,$3,$4)")
            .bind(challenge_id)
            .bind(authenticated.user.id)
            .bind(code_hash)
            .bind(expires_at)
            .execute(&self.pool)
            .await?;

        let delivery = self
            .email
            .send_admin_otp(&AdminOtpEmail {
                to: authenticated.user.email.clone(),
                otp_code,
                expiry_minutes: EXPIRY_MINUTES.to_string(),
                request_time: Utc::now().to_rfc3339(),
                request_ip: metadata.ip,
                request_device: metadata.device,
                challenge_id,
            })
            .await;
        if let Err(error) = delivery {
            // Do not count an undelivered code against the request limit.
            sqlx::query("DELETE FROM admin_otp_challenges WHERE id=$1").bind(challenge_id).execute(&self.pool).await?;
            return Err(error);
        }

        Ok(AdminOtpChallenge {
            challenge_id,
            expires_in: (EXPIRY_MINUTES * 60) as i32,
            masked_email: mask_email(&authenticated.user.email),
        })
    }

    pub async fn verify_admin_otp(&self, challenge_id: Uuid, code: &str) -> AppResult<AuthResult> {
        if code.len() != 6 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(AppError::Unauthenticated("invalid or expired verification code".into()));
        }
        let mut tx = self.pool.begin().await?;
        let challenge: Option<(Uuid, String, DateTime<Utc>, i16, Option<DateTime<Utc>>)> = sqlx::query_as(
            "SELECT user_id,code_hash,expires_at,attempts,consumed_at
             FROM admin_otp_challenges WHERE id=$1 FOR UPDATE",
        )
        .bind(challenge_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((user_id, code_hash, expires_at, attempts, consumed_at)) = challenge else {
            return Err(AppError::Unauthenticated("invalid or expired verification code".into()));
        };
        if consumed_at.is_some() || expires_at <= Utc::now() || attempts >= 5 {
            return Err(AppError::Unauthenticated("invalid or expired verification code".into()));
        }
        let valid = password::verify_password(code.to_string(), code_hash).await?;
        if !valid {
            sqlx::query("UPDATE admin_otp_challenges SET attempts=attempts+1 WHERE id=$1")
                .bind(challenge_id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            return Err(AppError::Unauthenticated("invalid or expired verification code".into()));
        }
        sqlx::query("UPDATE admin_otp_challenges SET consumed_at=NOW() WHERE id=$1")
            .bind(challenge_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        let user = repository::find_by_id(&self.pool, user_id).await?.ok_or(AppError::NotFound("user"))?;
        let roles = repository::roles_for_user(&self.pool, user_id).await?;
        if !roles.iter().any(|role| role == ROLE_ADMIN) {
            return Err(AppError::Forbidden("admin role required".into()));
        }
        repository::touch_last_login(&self.pool, user_id).await?;
        let tokens = self.jwt.issue_pair(user_id, &roles)?;
        Ok(AuthResult { tokens, user, roles })
    }

    pub async fn google_auth(&self, id_token: &str) -> AppResult<AuthResult> {
        let verifier =
            self.google.as_ref().ok_or_else(|| AppError::Internal("Google authentication is not configured".into()))?;
        let identity = verifier.verify(id_token).await?;
        let email = validation::email(&identity.email)?;
        let first_name = validation::optional_text("firstName", identity.first_name.as_deref(), 100)?;
        let last_name = validation::optional_text("lastName", identity.last_name.as_deref(), 100)?;
        let display_name = validation::optional_text("displayName", identity.display_name.as_deref(), 200)?
            .unwrap_or_else(|| derive_display_name(&first_name, &last_name, &None, &email));

        let mut tx = self.pool.begin().await?;
        let (user, is_new) =
            if let Some(user) = repository::find_by_identity(&mut *tx, "google", &identity.subject).await? {
                (user, false)
            } else if let Some(user) = repository::find_by_email(&mut *tx, &email).await? {
                if !identity.email_is_authoritative {
                    return Err(AppError::Conflict(
                        "an account already uses this email; sign in to that account before linking Google".into(),
                    ));
                }
                repository::link_identity(
                    &mut *tx,
                    user.id,
                    "google",
                    &identity.subject,
                    &email,
                    identity.picture_url.as_deref(),
                )
                .await?;
                (user, false)
            } else {
                let user =
                    repository::insert_external_user(&mut *tx, &email, &first_name, &last_name, &display_name).await?;
                repository::link_identity(
                    &mut *tx,
                    user.id,
                    "google",
                    &identity.subject,
                    &email,
                    identity.picture_url.as_deref(),
                )
                .await?;
                repository::assign_role(&mut *tx, user.id, ROLE_LEARNER).await?;
                (user, true)
            };
        if user.status != "active" {
            return Err(AppError::Forbidden("this account is not active".into()));
        }
        repository::mark_email_verified(&mut *tx, user.id).await?;
        repository::assign_role(&mut *tx, user.id, ROLE_LEARNER).await?;
        tx.commit().await?;

        if is_new {
            self.send_welcome(&user);
        }

        let user = repository::find_by_id(&self.pool, user.id).await?.ok_or(AppError::NotFound("user"))?;
        let roles = repository::roles_for_user(&self.pool, user.id).await?;
        let tokens = self.jwt.issue_pair(user.id, &roles)?;
        Ok(AuthResult { tokens, user, roles })
    }

    /// Exchange a valid refresh token for a fresh token pair. Roles and account
    /// status are re-read from the database, so changes apply at refresh time.
    pub async fn refresh(&self, refresh_token: &str) -> AppResult<AuthResult> {
        let claims = self.jwt.verify(refresh_token, TokenKind::Refresh)?;
        let user = repository::find_by_id(&self.pool, claims.sub)
            .await?
            .ok_or_else(|| AppError::Unauthenticated("invalid or expired token".into()))?;
        if user.status != "active" {
            return Err(AppError::Forbidden("this account is not active".into()));
        }
        let roles = repository::roles_for_user(&self.pool, user.id).await?;
        let tokens = self.jwt.issue_pair(user.id, &roles)?;
        Ok(AuthResult { tokens, user, roles })
    }

    pub async fn get(&self, user_id: Uuid) -> AppResult<(UserRecord, Vec<String>)> {
        let user = repository::find_by_id(&self.pool, user_id).await?.ok_or(AppError::NotFound("user"))?;
        let roles = repository::roles_for_user(&self.pool, user_id).await?;
        Ok((user, roles))
    }

    pub async fn learning_profile(&self, user_id: Uuid) -> AppResult<Option<LearningProfile>> {
        repository::learning_profile(&self.pool, user_id).await
    }

    pub async fn leaderboard(&self, period: LeaderboardPeriod, limit: i64) -> AppResult<Vec<LeaderboardEntry>> {
        repository::leaderboard(&self.pool, period, limit).await
    }

    pub async fn complete_onboarding(
        &self,
        user_id: Uuid,
        username: Option<String>,
        grade_id: Uuid,
        subject_ids: Vec<Uuid>,
    ) -> AppResult<LearningProfile> {
        if subject_ids.is_empty() {
            return Err(AppError::validation("choose at least one subject"));
        }
        let mut unique = subject_ids;
        unique.sort_unstable();
        unique.dedup();
        let mut tx = self.pool.begin().await?;
        if let Some(username) = username {
            let username = validation::username(&username)?;
            repository::update_username(&mut *tx, user_id, &username).await.map_err(|error| match error {
                AppError::Conflict(_) => AppError::Conflict("username is already in use".into()),
                other => other,
            })?;
        }
        repository::save_learning_profile(&mut tx, user_id, grade_id, &unique).await?;
        tx.commit().await?;
        repository::learning_profile(&self.pool, user_id).await?.ok_or(AppError::NotFound("learning profile"))
    }

    /// Ensure an admin account exists (used at startup when BOOTSTRAP_ADMIN_* is set).
    /// An existing account with that email is promoted; its password is left untouched.
    pub async fn bootstrap_admin(&self, email: &str, password_plain: &str) -> AppResult<()> {
        let email = validation::email(email)?;
        password::validate_password_policy(password_plain)?;

        let mut tx = self.pool.begin().await?;
        let user = match repository::find_by_email(&mut *tx, &email).await? {
            Some(u) => u,
            None => {
                let hash = password::hash_password(password_plain.to_string()).await?;
                repository::insert_user(
                    &mut *tx,
                    &NewUser {
                        display_name: derive_display_name(&None, &None, &None, &email),
                        email,
                        username: None,
                        password_hash: hash,
                        first_name: None,
                        last_name: None,
                    },
                )
                .await?
            }
        };
        repository::assign_role(&mut *tx, user.id, ROLE_LEARNER).await?;
        repository::assign_role(&mut *tx, user.id, ROLE_ADMIN).await?;
        tx.commit().await?;
        Ok(())
    }

    /// [admin] Create a new administrator, or promote an existing learner and set their password.
    /// Returns the account with roles. Already-admin emails are rejected.
    pub async fn create_administrator(
        &self,
        email: &str,
        password_plain: &str,
        first_name: Option<String>,
        last_name: Option<String>,
    ) -> AppResult<(UserRecord, Vec<String>)> {
        let email = validation::email(email)?;
        password::validate_password_policy(password_plain)?;
        let first_name = validation::optional_text("firstName", first_name.as_deref(), 100)?;
        let last_name = validation::optional_text("lastName", last_name.as_deref(), 100)?;
        let hash = password::hash_password(password_plain.to_string()).await?;

        let mut tx = self.pool.begin().await?;
        let user = match repository::find_by_email(&mut *tx, &email).await? {
            Some(existing) => {
                let roles = repository::roles_for_user(&mut *tx, existing.id).await?;
                if roles.iter().any(|r| r == ROLE_ADMIN) {
                    return Err(AppError::Conflict("that email is already an administrator".into()));
                }
                if existing.status != "active" {
                    return Err(AppError::validation("that account is not active and cannot be promoted"));
                }
                repository::set_password_hash(&mut *tx, existing.id, &hash).await?;
                repository::assign_role(&mut *tx, existing.id, ROLE_ADMIN).await?;
                // Refresh the row so password_hash is current; roles are loaded after commit.
                repository::find_by_id(&mut *tx, existing.id).await?.ok_or(AppError::NotFound("user"))?
            }
            None => {
                let display_name = derive_display_name(&first_name, &last_name, &None, &email);
                let created = repository::insert_user(
                    &mut *tx,
                    &NewUser {
                        email,
                        username: None,
                        password_hash: hash,
                        first_name,
                        last_name,
                        display_name,
                    },
                )
                .await
                .map_err(|e| match e {
                    AppError::Conflict(_) => AppError::Conflict("email is already in use".into()),
                    other => other,
                })?;
                repository::assign_role(&mut *tx, created.id, ROLE_LEARNER).await?;
                repository::assign_role(&mut *tx, created.id, ROLE_ADMIN).await?;
                created
            }
        };
        tx.commit().await?;
        let roles = repository::roles_for_user(&self.pool, user.id).await?;
        Ok((user, roles))
    }

    pub async fn list_administrators(&self) -> AppResult<Vec<(UserRecord, Vec<String>)>> {
        let users = repository::list_administrators(&self.pool).await?;
        let mut out = Vec::with_capacity(users.len());
        for user in users {
            let roles = repository::roles_for_user(&self.pool, user.id).await?;
            out.push((user, roles));
        }
        Ok(out)
    }

    async fn dummy_hash(&self) -> AppResult<String> {
        self.dummy_hash.get_or_try_init(|| password::hash_password("dummy-password-for-timing".into())).await.cloned()
    }

    fn send_welcome(&self, user: &UserRecord) {
        let email = self.email.clone();
        let user_id = user.id;
        let to = user.email.clone();
        let name = user
            .first_name
            .as_deref()
            .or(user.display_name.as_deref())
            .or(user.username.as_deref())
            .unwrap_or("Learner")
            .to_string();
        tokio::spawn(async move {
            if let Err(error) = email.send_welcome(user_id, &to, &name).await {
                tracing::warn!(%error, %user_id, "welcome email could not be sent");
            }
        });
    }
}

fn derive_display_name(
    first: &Option<String>,
    last: &Option<String>,
    username: &Option<String>,
    email: &str,
) -> String {
    let full = [first.as_deref(), last.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ");
    if !full.is_empty() {
        full
    } else if let Some(u) = username {
        u.clone()
    } else {
        email.split('@').next().unwrap_or("Learner").to_string()
    }
}

fn mask_email(email: &str) -> String {
    let Some((local, domain)) = email.split_once('@') else { return "***".into() };
    let first = local.chars().next().unwrap_or('*');
    format!("{first}***@{domain}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_name_fallbacks() {
        let f = Some("Samuel".to_string());
        let l = Some("Otieno".to_string());
        let u = Some("sam_o".to_string());
        assert_eq!(derive_display_name(&f, &l, &u, "x@y.com"), "Samuel Otieno");
        assert_eq!(derive_display_name(&f, &None, &u, "x@y.com"), "Samuel");
        assert_eq!(derive_display_name(&None, &None, &u, "x@y.com"), "sam_o");
        assert_eq!(derive_display_name(&None, &None, &None, "x@y.com"), "x");
    }
}

//! The authenticated principal and authorisation guards used by resolvers.

use async_graphql::Context;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

pub const ROLE_LEARNER: &str = "learner";
pub const ROLE_ADMIN: &str = "admin";

#[derive(Debug, Clone)]
pub struct RequestMetadata {
    pub ip: String,
    pub device: String,
}

/// Inserted into the GraphQL request data by the HTTP layer when a valid
/// access token is presented. Absent for anonymous requests.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub roles: Vec<String>,
}

impl AuthUser {
    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r == role)
    }

    pub fn is_admin(&self) -> bool {
        self.has_role(ROLE_ADMIN)
    }
}

pub fn require_auth<'a>(ctx: &'a Context<'_>) -> AppResult<&'a AuthUser> {
    ctx.data_opt::<AuthUser>().ok_or_else(|| AppError::Unauthenticated("authentication required".into()))
}

pub fn require_admin<'a>(ctx: &'a Context<'_>) -> AppResult<&'a AuthUser> {
    let user = require_auth(ctx)?;
    if user.is_admin() {
        Ok(user)
    } else {
        Err(AppError::Forbidden("admin role required".into()))
    }
}

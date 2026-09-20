//! One error type for the whole application.
//!
//! * Services and repositories return `Result<T, AppError>`.
//! * The GraphQL layer converts `AppError` into a GraphQL error carrying a stable
//!   machine-readable `extensions.code`, so clients never parse messages.
//! * Internal errors (database, hashing, ...) are logged in full but reported to the
//!   client as a generic message. Never leak internals.

use async_graphql::ErrorExtensions;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Unauthenticated(String),

    #[error("{0}")]
    Forbidden(String),

    #[error("{0}")]
    Validation(String),

    #[error("{0} not found")]
    NotFound(&'static str),

    #[error("{0}")]
    Conflict(String),

    #[error("{0}")]
    LimitReached(String),

    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn validation(msg: impl Into<String>) -> Self {
        Self::Validation(msg.into())
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Unauthenticated(_) => "UNAUTHENTICATED",
            Self::Forbidden(_) => "FORBIDDEN",
            Self::Validation(_) => "BAD_USER_INPUT",
            Self::NotFound(_) => "NOT_FOUND",
            Self::Conflict(_) => "CONFLICT",
            Self::LimitReached(_) => "LIMIT_REACHED",
            Self::Internal(_) => "INTERNAL",
        }
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        if let sqlx::Error::Database(db) = &err {
            match db.code().as_deref() {
                // unique_violation
                Some("23505") => return Self::Conflict("resource already exists".into()),
                // foreign_key_violation
                Some("23503") => {
                    return Self::Validation("referenced resource does not exist or is inconsistent".into())
                }
                // check_violation
                Some("23514") => return Self::Validation("value violates a data constraint".into()),
                _ => {}
            }
        }
        Self::Internal(err.to_string())
    }
}

impl From<sqlx::migrate::MigrateError> for AppError {
    fn from(err: sqlx::migrate::MigrateError) -> Self {
        Self::Internal(err.to_string())
    }
}

/// Returned by GraphQL resolvers. A newtype (rather than converting `AppError`
/// directly) so we can attach `extensions.code` without clashing with
/// async-graphql's blanket `From<T: Display>` implementation.
#[derive(Debug)]
pub struct ApiError(pub async_graphql::Error);

impl From<AppError> for ApiError {
    fn from(err: AppError) -> Self {
        let gql = match &err {
            AppError::Internal(detail) => {
                tracing::error!(error = %detail, "internal error");
                async_graphql::Error::new("Internal server error")
            }
            other => async_graphql::Error::new(other.to_string()),
        };
        let code = err.code();
        ApiError(gql.extend_with(|_, ext| ext.set("code", code)))
    }
}

impl From<async_graphql::Error> for ApiError {
    fn from(err: async_graphql::Error) -> Self {
        ApiError(err)
    }
}

impl From<ApiError> for async_graphql::Error {
    fn from(err: ApiError) -> Self {
        err.0
    }
}

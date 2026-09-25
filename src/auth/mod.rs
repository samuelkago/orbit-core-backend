//! Authentication & authorisation primitives (no business logic).

pub mod context;
pub mod google;
pub mod jwt;
pub mod password;

pub use context::{require_admin, require_auth, AuthUser, RequestMetadata};
pub use google::{GoogleIdentity, GoogleTokenVerifier};
pub use jwt::{JwtService, TokenKind, TokenPair};

//! HTTP delivery: axum router, GraphQL endpoint, health probes, middleware.

use std::time::Duration;

use async_graphql::http::GraphiQLSource;
use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::{Html, IntoResponse, Redirect},
    routing::{get, post},
    Json, Router,
};
use sqlx::PgPool;
use tower_http::{
    cors::{AllowOrigin, Any, CorsLayer},
    limit::RequestBodyLimitLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

use crate::{
    auth::{AuthUser, JwtService, RequestMetadata, TokenKind},
    config::Config,
    graphql::AppSchema,
    payment::service::PaymentService,
};

#[derive(Clone)]
pub struct AppState {
    pub schema: AppSchema,
    pub pool: PgPool,
    pub jwt: JwtService,
    pub payments: PaymentService,
    pub enable_playground: bool,
    pub web_app_url: String,
}

pub fn router(state: AppState, cfg: &Config) -> Router {
    Router::new()
        .route("/graphql", post(graphql_handler).get(playground))
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/payments/paystack/callback", get(paystack_callback))
        .route("/payments/paystack/webhook", post(paystack_webhook))
        .with_state(state)
        .layer(TraceLayer::new_for_http())
        .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, Duration::from_secs(30)))
        .layer(RequestBodyLimitLayer::new(1024 * 1024))
        .layer(cors(cfg))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
}

#[derive(serde::Deserialize)]
struct PaystackCallbackQuery {
    reference: Option<String>,
    trxref: Option<String>,
}

#[derive(serde::Deserialize)]
struct PaystackWebhookEvent {
    event: String,
    data: PaystackWebhookData,
}

#[derive(serde::Deserialize)]
struct PaystackWebhookData {
    reference: String,
}

async fn paystack_callback(State(state): State<AppState>, Query(query): Query<PaystackCallbackQuery>) -> Redirect {
    let reference = query.reference.or(query.trxref);
    let (status, product, reference) = match reference {
        Some(reference) => match state.payments.verify_reference(&reference).await {
            Ok(confirmation) => (confirmation.status, confirmation.account_tier, Some(reference)),
            Err(error) => {
                tracing::warn!(%error, %reference, "Paystack callback verification failed");
                ("pending".to_string(), "unknown".to_string(), Some(reference))
            }
        },
        None => ("invalid".to_string(), "unknown".to_string(), None),
    };
    let reference_query = reference.map(|value| format!("&reference={value}")).unwrap_or_default();
    Redirect::to(&format!(
        "{}/payment/callback?status={status}&type={product}{reference_query}",
        state.web_app_url.trim_end_matches('/')
    ))
}

async fn paystack_webhook(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> impl IntoResponse {
    let signature = headers.get("x-paystack-signature").and_then(|value| value.to_str().ok());
    let signature_valid = signature.map(|value| state.payments.valid_webhook_signature(&body, value)).transpose();
    match signature_valid {
        Ok(Some(true)) => {}
        Ok(_) => return StatusCode::UNAUTHORIZED,
        Err(error) => {
            tracing::error!(%error, "Paystack webhook signature validation failed");
            return StatusCode::INTERNAL_SERVER_ERROR;
        }
    }
    let event: PaystackWebhookEvent = match serde_json::from_slice(&body) {
        Ok(event) => event,
        Err(error) => {
            tracing::warn!(%error, "invalid Paystack webhook payload");
            return StatusCode::BAD_REQUEST;
        }
    };
    if event.event != "charge.success" {
        return StatusCode::OK;
    }
    match state.payments.verify_reference(&event.data.reference).await {
        Ok(confirmation) if confirmation.status == "success" => StatusCode::OK,
        Ok(confirmation) => {
            tracing::warn!(status = %confirmation.status, reference = %confirmation.reference, "Paystack webhook transaction not successful");
            StatusCode::OK
        }
        Err(error) => {
            tracing::error!(%error, reference = %event.data.reference, "Paystack webhook verification failed");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

fn cors(cfg: &Config) -> CorsLayer {
    let layer = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
        .max_age(Duration::from_secs(3600));

    if cfg.cors_allowed_origins.iter().any(|o| o == "*") {
        return layer.allow_origin(Any);
    }
    let origins: Vec<HeaderValue> = cfg.cors_allowed_origins.iter().filter_map(|o| o.parse().ok()).collect();
    layer.allow_origin(AllowOrigin::list(origins))
}

/// A missing/invalid/expired token means "anonymous", not an HTTP error: public
/// operations (login, register, refreshToken) must keep working with a stale token,
/// and protected resolvers answer with a GraphQL `UNAUTHENTICATED` error themselves.
fn authenticate(headers: &HeaderMap, jwt: &JwtService) -> Option<AuthUser> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let token = value.strip_prefix("Bearer ").or_else(|| value.strip_prefix("bearer "))?.trim();
    let claims = jwt.verify(token, TokenKind::Access).ok()?;
    Some(AuthUser { id: claims.sub, roles: claims.roles })
}

async fn graphql_handler(State(state): State<AppState>, headers: HeaderMap, req: GraphQLRequest) -> GraphQLResponse {
    let mut request = req.into_inner();
    request = request.data(request_metadata(&headers));
    if let Some(user) = authenticate(&headers, &state.jwt) {
        request = request.data(user);
    }
    state.schema.execute(request).await.into()
}

fn request_metadata(headers: &HeaderMap) -> RequestMetadata {
    let ip = headers
        .get("cf-connecting-ip")
        .or_else(|| headers.get("x-real-ip"))
        .or_else(|| headers.get("x-forwarded-for"))
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Unavailable");
    let device = headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Unavailable");
    RequestMetadata { ip: ip.chars().take(64).collect(), device: device.chars().take(240).collect() }
}

async fn playground(State(state): State<AppState>) -> impl IntoResponse {
    if state.enable_playground {
        Html(GraphiQLSource::build().endpoint("/graphql").finish()).into_response()
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}

/// Liveness: the process is up.
async fn health() -> impl IntoResponse {
    Json(serde_json::json!({ "status": "ok" }))
}

/// Readiness: the database is reachable.
async fn ready(State(state): State<AppState>) -> impl IntoResponse {
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => (StatusCode::OK, Json(serde_json::json!({ "status": "ready" }))),
        Err(e) => {
            tracing::error!(error = %e, "readiness check failed");
            (StatusCode::SERVICE_UNAVAILABLE, Json(serde_json::json!({ "status": "database unavailable" })))
        }
    }
}

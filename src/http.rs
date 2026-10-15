//! HTTP delivery: axum router, GraphQL endpoint, health probes, middleware.

use std::time::Duration;

use async_graphql::http::GraphiQLSource;
use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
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
    draft::{model::IngestDraft, service::DraftService},
    error::AppError,
    forge::{
        model::{ClaimRequest, FinishRequest, Heartbeat, ProgressUpdate},
        service::ForgeService,
    },
    graphql::AppSchema,
    payment::service::PaymentService,
};

#[derive(Clone)]
pub struct AppState {
    pub schema: AppSchema,
    pub pool: PgPool,
    pub jwt: JwtService,
    pub payments: PaymentService,
    pub drafts: DraftService,
    pub forge: ForgeService,
    /// Shared secret for machine clients (the forge service). `None` disables `/internal/*`.
    pub forge_service_key: Option<String>,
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
        .route("/internal/quiz-drafts", post(ingest_quiz_draft))
        .route("/internal/forge/heartbeat", post(forge_heartbeat))
        .route("/internal/forge/jobs/claim", post(forge_claim))
        .route("/internal/forge/jobs/{id}/progress", post(forge_progress))
        .route("/internal/forge/jobs/{id}/finish", post(forge_finish))
        .route("/internal/forge/lessons", get(forge_lessons))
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

/// Machine-to-machine endpoint used by the forge service to stage AI-generated quizzes.
/// Drafts are never visible to learners until an admin approves them.
async fn ingest_quiz_draft(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<IngestDraft>,
) -> axum::response::Response {
    if let Some(denied) = service_auth(&state, &headers) {
        return denied;
    }
    match state.drafts.ingest(body).await {
        Ok(result) => {
            let status = if result.created { StatusCode::CREATED } else { StatusCode::OK };
            (status, Json(result)).into_response()
        }
        Err(error) => {
            let status = match &error {
                AppError::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
                AppError::Conflict(_) => StatusCode::CONFLICT,
                AppError::NotFound(_) => StatusCode::NOT_FOUND,
                _ => {
                    tracing::error!(%error, "quiz draft ingestion failed");
                    return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "internal error" })))
                        .into_response();
                }
            };
            (status, Json(serde_json::json!({ "error": error.to_string() }))).into_response()
        }
    }
}

/// Shared-secret check for machine endpoints. `Some(response)` means the request must be refused.
fn service_auth(state: &AppState, headers: &HeaderMap) -> Option<axum::response::Response> {
    let Some(expected) = state.forge_service_key.as_deref() else {
        return Some(StatusCode::NOT_FOUND.into_response());
    };
    let presented = headers.get("x-service-key").and_then(|v| v.to_str().ok()).unwrap_or_default();
    if !constant_time_eq(presented.as_bytes(), expected.as_bytes()) {
        return Some(StatusCode::UNAUTHORIZED.into_response());
    }
    None
}

fn forge_error(error: AppError) -> axum::response::Response {
    let status = match &error {
        AppError::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
        AppError::NotFound(_) => StatusCode::NOT_FOUND,
        AppError::Conflict(_) => StatusCode::CONFLICT,
        _ => {
            tracing::error!(%error, "forge endpoint failed");
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "internal error" })))
                .into_response();
        }
    };
    (status, Json(serde_json::json!({ "error": error.to_string() }))).into_response()
}

/// The worker reports it is alive, with its metrics.
async fn forge_heartbeat(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Heartbeat>) -> axum::response::Response {
    if let Some(denied) = service_auth(&state, &headers) {
        return denied;
    }
    match state.forge.heartbeat(body).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => forge_error(error),
    }
}

/// The worker asks for work. 204 means the queue is empty.
async fn forge_claim(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<ClaimRequest>) -> axum::response::Response {
    if let Some(denied) = service_auth(&state, &headers) {
        return denied;
    }
    match state.forge.claim(&body.worker_id).await {
        Ok(Some(job)) => Json(serde_json::json!({ "id": job.id, "kind": job.kind, "params": job.params.0 })).into_response(),
        Ok(None) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => forge_error(error),
    }
}

/// Progress for a running job. The reply says whether an admin asked to cancel it.
async fn forge_progress(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    Json(body): Json<ProgressUpdate>,
) -> axum::response::Response {
    if let Some(denied) = service_auth(&state, &headers) {
        return denied;
    }
    match state.forge.progress(id, body).await {
        Ok(cancel) => Json(serde_json::json!({ "cancel": cancel })).into_response(),
        Err(error) => forge_error(error),
    }
}

async fn forge_finish(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    Json(body): Json<FinishRequest>,
) -> axum::response::Response {
    if let Some(denied) = service_auth(&state, &headers) {
        return denied;
    }
    match state.forge.finish(id, body).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => forge_error(error),
    }
}

#[derive(serde::Deserialize)]
struct LessonsQuery {
    grade_code: Option<String>,
    subject_code: Option<String>,
    limit: Option<i64>,
}

/// Recent admin corrections the worker injects into the next quiz prompt.
async fn forge_lessons(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<LessonsQuery>,
) -> axum::response::Response {
    if let Some(denied) = service_auth(&state, &headers) {
        return denied;
    }
    match state
        .drafts
        .feedback_lessons(q.grade_code.as_deref(), q.subject_code.as_deref(), q.limit.unwrap_or(20))
        .await
    {
        Ok(rows) => Json(serde_json::json!({
            "lessons": rows.into_iter().map(|r| serde_json::json!({
                "rating": r.rating,
                "comment": r.comment,
                "question_text": r.question_text,
                "concept": r.concept_name,
                "grade_code": r.grade_code,
                "subject_code": r.subject_code,
            })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(error) => forge_error(error),
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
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

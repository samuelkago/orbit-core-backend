use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;
use sqlx::{types::Json, FromRow};
use uuid::Uuid;

/// A worker that has not been heard from for this long is shown as offline.
pub const ONLINE_WITHIN_SECS: i64 = 60;

#[derive(Debug, Clone, FromRow)]
pub struct JobRecord {
    pub id: Uuid,
    pub kind: String,
    pub params: Json<Value>,
    pub status: String,
    pub cancel_requested: bool,
    pub progress_done: i32,
    pub progress_total: i32,
    pub message: Option<String>,
    pub result: Option<Json<Value>>,
    pub error: Option<String>,
    pub requested_by: Option<Uuid>,
    pub worker_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
}

/// Admin-uploaded Markdown note used only by the AI service (never sold on the web).
#[derive(Debug, Clone, FromRow)]
pub struct DocumentRecord {
    pub id: Uuid,
    pub title: String,
    pub grade_id: Uuid,
    pub subject_id: Uuid,
    pub grade_code: String,
    pub subject_code: String,
    pub object_key: String,
    pub file_name: String,
    pub size_bytes: i64,
    pub uploaded_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct DocumentUpload {
    pub upload_url: String,
    pub object_key: String,
    pub content_type: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct WorkerRecord {
    pub worker_id: String,
    pub version: Option<String>,
    pub metrics: Json<Value>,
    pub started_at: Option<DateTime<Utc>>,
    pub heartbeat_at: DateTime<Utc>,
}

impl WorkerRecord {
    pub fn is_online(&self, now: DateTime<Utc>) -> bool {
        (now - self.heartbeat_at).num_seconds() <= ONLINE_WITHIN_SECS
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    Generate,
    Ingest,
}

impl JobKind {
    pub fn as_str(self) -> &'static str {
        match self {
            JobKind::Generate => "generate",
            JobKind::Ingest => "ingest",
        }
    }
}

/// What a worker may report when it finishes a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FinishStatus {
    Succeeded,
    Failed,
    Cancelled,
}

impl FinishStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            FinishStatus::Succeeded => "succeeded",
            FinishStatus::Failed => "failed",
            FinishStatus::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Heartbeat {
    pub worker_id: String,
    pub version: Option<String>,
    #[serde(default)]
    pub metrics: Value,
    /// When the worker process started.
    pub started_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClaimRequest {
    pub worker_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProgressUpdate {
    pub worker_id: String,
    pub done: i32,
    pub total: i32,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FinishRequest {
    pub worker_id: String,
    pub status: FinishStatus,
    pub result: Option<Value>,
    pub error: Option<String>,
}

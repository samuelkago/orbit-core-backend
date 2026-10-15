use chrono::Utc;
use serde_json::{json, Value};
use sqlx::{types::Json, PgPool};
use uuid::Uuid;

use super::model::*;
use crate::{
    error::{AppError, AppResult},
    storage::ObjectStorage,
};

const COLS: &str = "id, kind, params, status, cancel_requested, progress_done, progress_total, message, result, error,
    requested_by, worker_id, created_at, started_at, finished_at";
const DOC_COLS: &str = "id, title, grade_id, subject_id, grade_code, subject_code, object_key, file_name, size_bytes,
    uploaded_by, created_at";
/// A running job whose worker has been silent this long is failed so the queue never wedges.
const STALE_RUNNING_SECS: i64 = 600;
const MAX_QUEUED: i64 = 20;
const MAX_COUNT: i64 = 20;
const MAX_TEXT: usize = 2000;
const MAX_MD_BYTES: i64 = 5 * 1024 * 1024;

#[derive(Clone)]
pub struct ForgeService {
    pool: PgPool,
    storage: ObjectStorage,
}

#[derive(Debug, Clone)]
pub struct ForgeStatus {
    pub worker: Option<WorkerRecord>,
    pub queued: i64,
    pub running: i64,
}

impl ForgeService {
    pub fn new(pool: PgPool, storage: ObjectStorage) -> Self {
        Self { pool, storage }
    }

    // ---- helper Markdown notes (admin only; never sold on the web) -------------------

    /// Short-lived PUT URL. Object key is always under `forge/{grade}/{subject}/…`.
    pub async fn create_document_upload(
        &self,
        grade_id: Uuid,
        subject_id: Uuid,
        file_name: &str,
        content_type: &str,
        size_bytes: i64,
    ) -> AppResult<DocumentUpload> {
        if size_bytes <= 0 || size_bytes > MAX_MD_BYTES {
            return Err(AppError::validation("Markdown file must be between 1 byte and 5 MB"));
        }
        let ct = content_type.trim().to_ascii_lowercase();
        if ct != "text/markdown" && ct != "text/plain" && ct != "application/octet-stream" {
            return Err(AppError::validation("helper notes must be Markdown (text/markdown)"));
        }
        let safe = safe_file_name(file_name)?;
        if !safe.to_ascii_lowercase().ends_with(".md") {
            return Err(AppError::validation("file name must end with .md"));
        }
        let (grade_code, subject_code) = self.lookup_codes(grade_id, subject_id).await?;
        let object_key = format!("forge/{grade_code}/{subject_code}/{}/{safe}", Uuid::new_v4());
        let (upload_url, expires_at) = self.storage.presign_put(&object_key, "text/markdown")?;
        Ok(DocumentUpload {
            upload_url,
            object_key,
            content_type: "text/markdown".into(),
            expires_at,
        })
    }

    pub async fn register_document(
        &self,
        admin_id: Uuid,
        title: &str,
        grade_id: Uuid,
        subject_id: Uuid,
        object_key: &str,
        file_name: &str,
        size_bytes: i64,
    ) -> AppResult<DocumentRecord> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 200 {
            return Err(AppError::validation("title must be 1-200 characters"));
        }
        if size_bytes <= 0 || size_bytes > MAX_MD_BYTES {
            return Err(AppError::validation("Markdown file must be between 1 byte and 5 MB"));
        }
        let safe = safe_file_name(file_name)?;
        if !safe.to_ascii_lowercase().ends_with(".md") {
            return Err(AppError::validation("file name must end with .md"));
        }
        let (grade_code, subject_code) = self.lookup_codes(grade_id, subject_id).await?;
        let expected = format!("forge/{grade_code}/{subject_code}/");
        if !object_key.starts_with(&expected) || object_key.contains("..") {
            return Err(AppError::validation("object key must match the grade and subject upload"));
        }
        sqlx::query_as::<_, DocumentRecord>(&format!(
            "INSERT INTO forge_documents
                (title, grade_id, subject_id, grade_code, subject_code, object_key, file_name, size_bytes, uploaded_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             RETURNING {DOC_COLS}"
        ))
        .bind(title)
        .bind(grade_id)
        .bind(subject_id)
        .bind(&grade_code)
        .bind(&subject_code)
        .bind(object_key)
        .bind(&safe)
        .bind(size_bytes)
        .bind(admin_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(db) if db.constraint().is_some_and(|c| c.contains("object_key")) => {
                AppError::Conflict("that file was already registered".into())
            }
            _ => e.into(),
        })
    }

    pub async fn list_documents(&self, limit: i64, offset: i64) -> AppResult<(Vec<DocumentRecord>, i64)> {
        let items = sqlx::query_as::<_, DocumentRecord>(&format!(
            "SELECT {DOC_COLS} FROM forge_documents WHERE deleted_at IS NULL
             ORDER BY created_at DESC, id LIMIT $1 OFFSET $2"
        ))
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        let total: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM forge_documents WHERE deleted_at IS NULL").fetch_one(&self.pool).await?;
        Ok((items, total))
    }

    pub async fn delete_document(&self, id: Uuid) -> AppResult<DocumentRecord> {
        let row = sqlx::query_as::<_, DocumentRecord>(&format!(
            "UPDATE forge_documents SET deleted_at = NOW()
             WHERE id = $1 AND deleted_at IS NULL
             RETURNING {DOC_COLS}"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AppError::NotFound("forge document"))?;
        // Best-effort S3 delete so the next ingest no longer sees the file.
        if let Err(e) = self.storage.delete_object(&row.object_key).await {
            tracing::warn!(error = %e, key = %row.object_key, "forge document soft-deleted but S3 delete failed");
        }
        Ok(row)
    }

    async fn lookup_codes(&self, grade_id: Uuid, subject_id: Uuid) -> AppResult<(String, String)> {
        let grade: Option<(String,)> = sqlx::query_as("SELECT code FROM grades WHERE id = $1")
            .bind(grade_id)
            .fetch_optional(&self.pool)
            .await?;
        let Some((grade_code,)) = grade else {
            return Err(AppError::NotFound("grade"));
        };
        let subject: Option<(String,)> = sqlx::query_as(
            "SELECT s.code FROM subjects s
             JOIN grade_subjects gs ON gs.subject_id = s.id
             WHERE s.id = $1 AND gs.grade_id = $2 AND gs.is_active = TRUE",
        )
        .bind(subject_id)
        .bind(grade_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some((subject_code,)) = subject else {
            return Err(AppError::validation("that subject is not offered in the chosen grade"));
        };
        Ok((grade_code, subject_code))
    }

    // ---- admin side -----------------------------------------------------------------

    pub async fn enqueue(&self, admin_id: Uuid, kind: JobKind, params: Value) -> AppResult<JobRecord> {
        let params = match kind {
            JobKind::Generate => validate_generate(&params)?,
            JobKind::Ingest => validate_ingest(&params)?,
        };
        let mut tx = self.pool.begin().await?;
        // Serialise enqueues so the limits below cannot be raced past.
        sqlx::query("SELECT pg_advisory_xact_lock(7270001)").execute(&mut *tx).await?;
        let queued: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM forge_jobs WHERE status = 'queued'")
            .fetch_one(&mut *tx)
            .await?;
        if queued >= MAX_QUEUED {
            return Err(AppError::LimitReached(format!("{MAX_QUEUED} jobs are already waiting; let some finish first")));
        }
        if kind == JobKind::Ingest {
            let busy: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM forge_jobs WHERE kind = 'ingest' AND status IN ('queued', 'running'))",
            )
            .fetch_one(&mut *tx)
            .await?;
            if busy {
                return Err(AppError::Conflict("an ingest job is already queued or running".into()));
            }
        }
        let job = sqlx::query_as::<_, JobRecord>(&format!(
            "INSERT INTO forge_jobs (kind, params, requested_by) VALUES ($1, $2, $3) RETURNING {COLS}"
        ))
        .bind(kind.as_str())
        .bind(Json(&params))
        .bind(admin_id)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(job)
    }

    pub async fn list(&self, status: Option<&str>, limit: i64, offset: i64) -> AppResult<(Vec<JobRecord>, i64)> {
        let items = sqlx::query_as::<_, JobRecord>(&format!(
            "SELECT {COLS} FROM forge_jobs WHERE ($1::text IS NULL OR status = $1)
             ORDER BY created_at DESC, id LIMIT $2 OFFSET $3"
        ))
        .bind(status)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        let total = sqlx::query_scalar("SELECT COUNT(*) FROM forge_jobs WHERE ($1::text IS NULL OR status = $1)")
            .bind(status)
            .fetch_one(&self.pool)
            .await?;
        Ok((items, total))
    }

    pub async fn get(&self, id: Uuid) -> AppResult<JobRecord> {
        sqlx::query_as::<_, JobRecord>(&format!("SELECT {COLS} FROM forge_jobs WHERE id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(AppError::NotFound("job"))
    }

    /// Queued jobs are cancelled at once; a running job is asked to stop and the worker confirms.
    pub async fn cancel(&self, id: Uuid) -> AppResult<JobRecord> {
        let updated = sqlx::query_as::<_, JobRecord>(&format!(
            "UPDATE forge_jobs SET
                 cancel_requested = TRUE,
                 status = CASE WHEN status = 'queued' THEN 'cancelled' ELSE status END,
                 finished_at = CASE WHEN status = 'queued' THEN NOW() ELSE finished_at END,
                 message = CASE WHEN status = 'queued' THEN 'cancelled before it started' ELSE message END
             WHERE id = $1 AND status IN ('queued', 'running') RETURNING {COLS}"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        match updated {
            Some(job) => Ok(job),
            None => {
                self.get(id).await?;
                Err(AppError::Conflict("this job has already finished".into()))
            }
        }
    }

    pub async fn status(&self) -> AppResult<ForgeStatus> {
        let worker = sqlx::query_as::<_, WorkerRecord>(
            "SELECT worker_id, version, metrics, started_at, heartbeat_at FROM forge_worker WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await?;
        let (queued, running): (i64, i64) = sqlx::query_as(
            "SELECT COUNT(*) FILTER (WHERE status = 'queued'), COUNT(*) FILTER (WHERE status = 'running')
             FROM forge_jobs WHERE status IN ('queued', 'running')",
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(ForgeStatus { worker, queued, running })
    }

    // ---- worker side ----------------------------------------------------------------

    pub async fn heartbeat(&self, hb: Heartbeat) -> AppResult<()> {
        let worker_id = clean_worker(&hb.worker_id)?;
        let metrics = if hb.metrics.is_object() { hb.metrics } else { json!({}) };
        sqlx::query(
            "INSERT INTO forge_worker (id, worker_id, version, metrics, started_at, heartbeat_at)
             VALUES (1, $1, $2, $3, $4, NOW())
             ON CONFLICT (id) DO UPDATE SET worker_id = EXCLUDED.worker_id, version = EXCLUDED.version,
                 metrics = EXCLUDED.metrics, started_at = EXCLUDED.started_at, heartbeat_at = NOW()",
        )
        .bind(worker_id)
        .bind(hb.version.map(|v| v.chars().take(40).collect::<String>()))
        .bind(Json(metrics))
        .bind(hb.started_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Hand the oldest queued job to this worker, or `None` when idle.
    pub async fn claim(&self, worker_id: &str) -> AppResult<Option<JobRecord>> {
        let worker_id = clean_worker(worker_id)?;
        // Anything still "running" for a silent worker will never finish: fail it.
        sqlx::query(
            "UPDATE forge_jobs SET status = 'failed', finished_at = NOW(), error = 'the worker stopped responding'
             WHERE status = 'running' AND COALESCE(heartbeat_at, started_at) < NOW() - make_interval(secs => $1)",
        )
        .bind(STALE_RUNNING_SECS as f64)
        .execute(&self.pool)
        .await?;
        Ok(sqlx::query_as::<_, JobRecord>(&format!(
            "UPDATE forge_jobs SET status = 'running', worker_id = $1, started_at = NOW(), heartbeat_at = NOW()
             WHERE id = (SELECT id FROM forge_jobs WHERE status = 'queued' ORDER BY created_at, id
                         FOR UPDATE SKIP LOCKED LIMIT 1)
             RETURNING {COLS}"
        ))
        .bind(worker_id)
        .fetch_optional(&self.pool)
        .await?)
    }

    /// Record progress. Returns whether an admin asked for the job to be cancelled.
    pub async fn progress(&self, job_id: Uuid, update: ProgressUpdate) -> AppResult<bool> {
        let message = update.message.map(|m| m.chars().take(300).collect::<String>());
        sqlx::query_scalar(
            "UPDATE forge_jobs SET progress_done = $3, progress_total = $4, message = COALESCE($5, message),
                 heartbeat_at = NOW()
             WHERE id = $1 AND worker_id = $2 AND status = 'running' RETURNING cancel_requested",
        )
        .bind(job_id)
        .bind(update.worker_id)
        .bind(update.done.max(0))
        .bind(update.total.max(0))
        .bind(message)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AppError::NotFound("running job"))
    }

    pub async fn finish(&self, job_id: Uuid, req: FinishRequest) -> AppResult<()> {
        let result = req.result.filter(|v| v.is_object());
        let error = req.error.map(|e| e.chars().take(MAX_TEXT).collect::<String>());
        let done = sqlx::query(
            "UPDATE forge_jobs SET status = $3, result = $4, error = $5, finished_at = NOW(),
                 progress_done = CASE WHEN $3 = 'succeeded' THEN GREATEST(progress_total, progress_done) ELSE progress_done END
             WHERE id = $1 AND worker_id = $2 AND status = 'running'",
        )
        .bind(job_id)
        .bind(req.worker_id)
        .bind(req.status.as_str())
        .bind(result.map(Json))
        .bind(error)
        .execute(&self.pool)
        .await?
        .rows_affected();
        if done == 0 {
            return Err(AppError::NotFound("running job"));
        }
        Ok(())
    }
}

pub fn is_online(worker: &WorkerRecord) -> bool {
    worker.is_online(Utc::now())
}

// ---- validation (pure) ----------------------------------------------------------------

fn text(params: &Value, key: &str, max: usize) -> AppResult<Option<String>> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => {
            let s = s.trim();
            if s.chars().count() > max {
                return Err(AppError::validation(format!("{key} is too long (max {max} characters)")));
            }
            Ok((!s.is_empty()).then(|| s.to_string()))
        }
        Some(_) => Err(AppError::validation(format!("{key} must be text"))),
    }
}

fn code(params: &Value, key: &str) -> AppResult<Option<String>> {
    let Some(value) = text(params, key, 20)? else { return Ok(None) };
    if !value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(AppError::validation(format!("{key} may only contain letters, digits, - and _")));
    }
    Ok(Some(value.to_uppercase()))
}

pub fn validate_generate(params: &Value) -> AppResult<Value> {
    let query = text(params, "query", 200)?.ok_or_else(|| AppError::validation("describe what to generate (query)"))?;
    if query.chars().count() < 3 {
        return Err(AppError::validation("query is too short"));
    }
    let count = match params.get("count") {
        None | Some(Value::Null) => 6,
        Some(v) => v.as_i64().ok_or_else(|| AppError::validation("count must be a whole number"))?,
    };
    if !(1..=MAX_COUNT).contains(&count) {
        return Err(AppError::validation(format!("count must be between 1 and {MAX_COUNT}")));
    }
    let difficulty = text(params, "difficulty", 10)?.unwrap_or_else(|| "medium".into()).to_lowercase();
    if !["easy", "medium", "hard"].contains(&difficulty.as_str()) {
        return Err(AppError::validation("difficulty must be easy, medium or hard"));
    }
    Ok(json!({
        "query": query,
        "count": count,
        "difficulty": difficulty,
        "grade_code": code(params, "grade_code")?,
        "subject_code": code(params, "subject_code")?,
    }))
}

pub fn validate_ingest(params: &Value) -> AppResult<Value> {
    let force = match params.get("force") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(AppError::validation("force must be true or false")),
    };
    Ok(json!({ "prefix": text(params, "prefix", 200)?, "force": force }))
}

fn safe_file_name(file_name: &str) -> AppResult<String> {
    let safe = file_name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches(['.', '-'])
        .to_string();
    if safe.is_empty() || safe.len() > 160 {
        return Err(AppError::validation("file name is invalid or too long"));
    }
    Ok(safe)
}

fn clean_worker(id: &str) -> AppResult<String> {
    let id = id.trim();
    if id.is_empty() || id.len() > 80 {
        return Err(AppError::validation("worker_id must be 1-80 characters"));
    }
    Ok(id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_params_are_normalised() {
        let v = validate_generate(&json!({"query": "  Grade 6 Maths - Fractions ", "grade_code": "g6", "subject_code": "math"})).unwrap();
        assert_eq!(v["query"], "Grade 6 Maths - Fractions");
        assert_eq!(v["count"], 6);
        assert_eq!(v["difficulty"], "medium");
        assert_eq!(v["grade_code"], "G6");
        assert_eq!(v["subject_code"], "MATH");
    }

    #[test]
    fn generate_params_are_bounded() {
        assert!(validate_generate(&json!({})).is_err());
        assert!(validate_generate(&json!({"query": "ab"})).is_err());
        assert!(validate_generate(&json!({"query": "fractions", "count": 0})).is_err());
        assert!(validate_generate(&json!({"query": "fractions", "count": 21})).is_err());
        assert!(validate_generate(&json!({"query": "fractions", "difficulty": "insane"})).is_err());
        assert!(validate_generate(&json!({"query": "fractions", "grade_code": "G6; DROP"})).is_err());
    }

    #[test]
    fn ingest_params_default_to_everything() {
        let v = validate_ingest(&json!({})).unwrap();
        assert_eq!(v["force"], false);
        assert!(v["prefix"].is_null());
        assert!(validate_ingest(&json!({"force": "yes"})).is_err());
    }
}

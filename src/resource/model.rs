use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct LearningResource {
    pub id: Uuid,
    pub source_title: String,
    pub description: String,
    pub preview_image_url: String,
    pub price_amount: i64,
    pub currency: String,
    pub grade_id: Uuid,
    pub subject_id: Uuid,
    pub document_object_key: String,
    pub is_published: bool,
    pub created_by: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct ResourceFilter {
    pub grade_id: Option<Uuid>,
    pub subject_id: Option<Uuid>,
    pub is_published: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct CreateResourceCmd {
    pub source_title: String,
    pub description: String,
    pub preview_image_url: String,
    pub price_amount: i64,
    pub currency: String,
    pub grade_id: Uuid,
    pub subject_id: Uuid,
    pub document_object_key: String,
    pub publish: bool,
}

#[derive(Debug)]
pub struct ResourceView {
    pub resource: LearningResource,
    pub has_access: bool,
}

#[derive(Debug)]
pub struct ResourceDownload {
    pub url: String,
    pub expires_at: DateTime<Utc>,
}

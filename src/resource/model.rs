use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct LearningResource {
    pub id: Uuid,
    pub slug: String,
    pub source_title: String,
    pub description: String,
    pub preview_image_url: String,
    pub price_amount: i64,
    pub currency: String,
    pub grade_id: Uuid,
    pub subject_id: Uuid,
    pub academic_year: i16,
    pub school_term: i16,
    pub resource_type: String,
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
    pub academic_year: Option<i16>,
    pub school_term: Option<i16>,
    pub resource_type: Option<String>,
    pub search: Option<String>,
    pub is_published: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct CreateResourceCmd {
    pub slug: Option<String>,
    pub source_title: String,
    pub description: String,
    pub preview_image_url: String,
    pub price_amount: i64,
    pub currency: String,
    pub grade_id: Uuid,
    pub subject_id: Uuid,
    pub academic_year: i16,
    pub school_term: i16,
    pub resource_type: String,
    pub document_object_key: String,
    pub publish: bool,
}

#[derive(Debug, Clone)]
pub struct UpdateResourceCmd {
    pub slug: Option<String>,
    pub source_title: String,
    pub description: String,
    pub preview_image_url: String,
    pub price_amount: i64,
    pub currency: String,
    pub grade_id: Uuid,
    pub subject_id: Uuid,
    pub academic_year: i16,
    pub school_term: i16,
    pub resource_type: String,
    pub document_object_key: Option<String>,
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

#[derive(Debug)]
pub struct ResourceUpload {
    pub upload_url: String,
    pub object_key: String,
    pub content_type: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
pub struct ResourcePurchaseReceipt {
    pub buyer_email: String,
    pub reference: String,
    pub amount: i64,
    pub currency: String,
    pub paid_at: Option<DateTime<Utc>>,
    pub payment_method: Option<String>,
    pub resource_title: String,
    pub subject: String,
    pub grade_level: String,
}

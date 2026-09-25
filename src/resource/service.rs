use sqlx::PgPool;
use uuid::Uuid;

use super::{
    model::{
        CreateResourceCmd, LearningResource, ResourceDownload, ResourceFilter, ResourcePurchaseReceipt, ResourceUpload,
        ResourceView, UpdateResourceCmd,
    },
    repository,
};
use crate::{
    error::{AppError, AppResult},
    storage::ObjectStorage,
};

#[derive(Clone)]
pub struct ResourceService {
    pool: PgPool,
    storage: ObjectStorage,
}

impl ResourceService {
    pub fn new(pool: PgPool, storage: ObjectStorage) -> Self {
        Self { pool, storage }
    }

    pub async fn create(&self, admin_id: Uuid, mut cmd: CreateResourceCmd) -> AppResult<LearningResource> {
        validate_fields(
            &cmd.source_title,
            &cmd.description,
            &cmd.preview_image_url,
            cmd.price_amount,
            Some(&cmd.document_object_key),
        )?;
        validate_catalogue(cmd.academic_year, cmd.school_term, &cmd.resource_type)?;
        cmd.slug = Some(normalize_slug(cmd.slug.as_deref().unwrap_or(&cmd.source_title))?);
        repository::insert(&self.pool, admin_id, &cmd).await
    }

    pub async fn update(&self, id: Uuid, mut cmd: UpdateResourceCmd) -> AppResult<LearningResource> {
        validate_fields(
            &cmd.source_title,
            &cmd.description,
            &cmd.preview_image_url,
            cmd.price_amount,
            cmd.document_object_key.as_deref(),
        )?;
        validate_catalogue(cmd.academic_year, cmd.school_term, &cmd.resource_type)?;
        cmd.slug = Some(normalize_slug(cmd.slug.as_deref().unwrap_or(&cmd.source_title))?);
        repository::update(&self.pool, id, &cmd).await?.ok_or(AppError::NotFound("resource"))
    }

    pub fn create_upload(&self, file_name: &str, content_type: &str, size_bytes: i64) -> AppResult<ResourceUpload> {
        const MAX_SIZE: i64 = 25 * 1024 * 1024;
        const ALLOWED_TYPES: &[&str] = &[
            "application/pdf",
            "application/msword",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "application/vnd.ms-powerpoint",
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        ];
        if size_bytes <= 0 || size_bytes > MAX_SIZE {
            return Err(AppError::validation("resource file must be between 1 byte and 25 MB"));
        }
        if !ALLOWED_TYPES.contains(&content_type) {
            return Err(AppError::validation("resource file must be a PDF, Word document, or PowerPoint presentation"));
        }
        let safe_name = file_name
            .trim()
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_') {
                    character
                } else {
                    '-'
                }
            })
            .collect::<String>()
            .trim_matches(['.', '-'])
            .to_string();
        if safe_name.is_empty() || safe_name.len() > 160 {
            return Err(AppError::validation("file name is invalid or too long"));
        }
        let object_key = format!("resources/{}/{}", Uuid::new_v4(), safe_name);
        let (upload_url, expires_at) = self.storage.presign_put(&object_key, content_type)?;
        Ok(ResourceUpload { upload_url, object_key, content_type: content_type.to_string(), expires_at })
    }

    pub async fn publish(&self, id: Uuid) -> AppResult<LearningResource> {
        repository::publish(&self.pool, id).await?.ok_or(AppError::NotFound("resource"))
    }

    pub async fn list(
        &self,
        user_id: Option<Uuid>,
        filter: ResourceFilter,
        limit: i64,
        offset: i64,
    ) -> AppResult<Vec<ResourceView>> {
        let rows = repository::list(&self.pool, filter, limit, offset).await?;
        let mut result = Vec::with_capacity(rows.len());
        for resource in rows {
            let has_access = resource.price_amount == 0
                || match user_id {
                    Some(user) => repository::has_access(&self.pool, user, resource.id).await?,
                    None => false,
                };
            result.push(ResourceView { resource, has_access });
        }
        Ok(result)
    }

    pub async fn count(&self, filter: ResourceFilter) -> AppResult<i64> {
        repository::count(&self.pool, filter).await
    }

    pub async fn get_published(&self, user_id: Option<Uuid>, id: Uuid) -> AppResult<ResourceView> {
        let resource = repository::get(&self.pool, id)
            .await?
            .filter(|item| item.is_published)
            .ok_or(AppError::NotFound("resource"))?;
        let has_access = resource.price_amount == 0
            || match user_id {
                Some(user) => repository::has_access(&self.pool, user, id).await?,
                None => false,
            };
        Ok(ResourceView { resource, has_access })
    }

    pub async fn get_published_by_slug(&self, user_id: Option<Uuid>, slug: &str) -> AppResult<ResourceView> {
        let resource = repository::get_by_slug(&self.pool, slug)
            .await?
            .filter(|item| item.is_published)
            .ok_or(AppError::NotFound("resource"))?;
        let has_access = resource.price_amount == 0
            || match user_id {
                Some(user) => repository::has_access(&self.pool, user, resource.id).await?,
                None => false,
            };
        Ok(ResourceView { resource, has_access })
    }

    pub async fn get_admin(&self, id: Uuid) -> AppResult<LearningResource> {
        repository::get(&self.pool, id).await?.ok_or(AppError::NotFound("resource"))
    }

    pub async fn download(&self, user_id: Option<Uuid>, id: Uuid) -> AppResult<ResourceDownload> {
        let resource = repository::get(&self.pool, id)
            .await?
            .filter(|item| item.is_published)
            .ok_or(AppError::NotFound("resource"))?;
        if resource.price_amount > 0 {
            let has_access = match user_id {
                Some(user) => repository::has_access(&self.pool, user, id).await?,
                None => false,
            };
            if !has_access {
                return Err(AppError::Forbidden("purchase required for this resource".into()));
            }
        }
        let (url, expires_at) = self.storage.presign_get(&resource.document_object_key)?;
        Ok(ResourceDownload { url, expires_at })
    }

    pub async fn download_purchase(&self, reference: &str, buyer_email: &str) -> AppResult<ResourceDownload> {
        let object_key: Option<String> = sqlx::query_scalar(
            "SELECT r.document_object_key FROM payments p JOIN learning_resources r ON r.id=p.resource_id
             WHERE p.reference=$1 AND lower(p.buyer_email)=lower($2) AND p.product_type='learning_resource' AND p.status='success' AND r.is_published=TRUE",
        ).bind(reference).bind(buyer_email.trim()).fetch_optional(&self.pool).await?;
        let object_key = object_key.ok_or(AppError::NotFound("completed purchase"))?;
        let (url, expires_at) = self.storage.presign_get(&object_key)?;
        Ok(ResourceDownload { url, expires_at })
    }

    pub async fn purchase_receipt(&self, reference: &str, buyer_email: &str) -> AppResult<ResourcePurchaseReceipt> {
        sqlx::query_as::<_, ResourcePurchaseReceipt>(
            "SELECT p.buyer_email, p.reference, p.amount, p.currency, p.paid_at,
                    p.provider_response->>'channel' AS payment_method,
                    r.source_title AS resource_title, s.name AS subject, g.name AS grade_level
             FROM payments p
             JOIN learning_resources r ON r.id=p.resource_id
             JOIN subjects s ON s.id=r.subject_id
             JOIN grades g ON g.id=r.grade_id
             WHERE p.reference=$1 AND lower(p.buyer_email)=lower($2)
               AND p.product_type='learning_resource' AND p.status='success'",
        )
        .bind(reference)
        .bind(buyer_email.trim())
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AppError::NotFound("completed purchase"))
    }

    pub async fn grant(&self, user_id: Uuid, resource_id: Uuid) -> AppResult<()> {
        repository::get(&self.pool, resource_id).await?.ok_or(AppError::NotFound("resource"))?;
        repository::grant_access(&self.pool, user_id, resource_id, None).await
    }
}

fn validate_fields(
    source_title: &str,
    description: &str,
    preview_image_url: &str,
    price_amount: i64,
    document_object_key: Option<&str>,
) -> AppResult<()> {
    if source_title.trim().is_empty() || description.trim().is_empty() {
        return Err(AppError::validation("title and description are required"));
    }
    if price_amount < 0 {
        return Err(AppError::validation("priceAmount cannot be negative"));
    }
    if !preview_image_url.starts_with("https://") && !preview_image_url.starts_with("http://") {
        return Err(AppError::validation("previewImageUrl must be an http(s) URL"));
    }
    if let Some(key) = document_object_key {
        if key.starts_with("http://") || key.starts_with("https://") || key.starts_with('/') || key.trim().is_empty() {
            return Err(AppError::validation("documentObjectKey must be a private bucket object key, not a URL"));
        }
    }
    Ok(())
}

fn normalize_slug(value: &str) -> AppResult<String> {
    let slug = value
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|character| if character.is_ascii_alphanumeric() { character } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() || slug.len() > 160 {
        return Err(AppError::validation("slug must contain letters or numbers and be at most 160 characters"));
    }
    Ok(slug)
}

fn validate_catalogue(academic_year: i16, school_term: i16, resource_type: &str) -> AppResult<()> {
    if !(2000..=2100).contains(&academic_year) {
        return Err(AppError::validation("academicYear must be between 2000 and 2100"));
    }
    if !(0..=3).contains(&school_term) {
        return Err(AppError::validation("schoolTerm must be 0 (all terms), 1, 2, or 3"));
    }
    if !matches!(
        resource_type,
        "revision_pack" | "past_paper" | "notes" | "worksheet" | "assessment" | "marking_scheme"
    ) {
        return Err(AppError::validation("resourceType is not supported"));
    }
    Ok(())
}

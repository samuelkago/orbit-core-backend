use sqlx::PgPool;
use uuid::Uuid;

use super::{
    model::{CreateResourceCmd, LearningResource, ResourceDownload, ResourceFilter, ResourceView},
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

    pub async fn create(&self, admin_id: Uuid, cmd: CreateResourceCmd) -> AppResult<LearningResource> {
        validate(&cmd)?;
        repository::insert(&self.pool, admin_id, &cmd).await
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

    pub async fn get_admin(&self, id: Uuid) -> AppResult<LearningResource> {
        repository::get(&self.pool, id).await?.ok_or(AppError::NotFound("resource"))
    }

    pub async fn download(&self, user_id: Uuid, id: Uuid) -> AppResult<ResourceDownload> {
        let resource = repository::get(&self.pool, id)
            .await?
            .filter(|item| item.is_published)
            .ok_or(AppError::NotFound("resource"))?;
        if resource.price_amount > 0 && !repository::has_access(&self.pool, user_id, id).await? {
            return Err(AppError::Forbidden("purchase required for this resource".into()));
        }
        let (url, expires_at) = self.storage.presign_get(&resource.document_object_key)?;
        Ok(ResourceDownload { url, expires_at })
    }

    pub async fn grant(&self, user_id: Uuid, resource_id: Uuid) -> AppResult<()> {
        repository::get(&self.pool, resource_id).await?.ok_or(AppError::NotFound("resource"))?;
        repository::grant_access(&self.pool, user_id, resource_id, None).await
    }
}

fn validate(cmd: &CreateResourceCmd) -> AppResult<()> {
    if cmd.source_title.trim().is_empty() || cmd.description.trim().is_empty() {
        return Err(AppError::validation("title and description are required"));
    }
    if cmd.price_amount < 0 {
        return Err(AppError::validation("priceAmount cannot be negative"));
    }
    if !cmd.preview_image_url.starts_with("https://") && !cmd.preview_image_url.starts_with("http://") {
        return Err(AppError::validation("previewImageUrl must be an http(s) URL"));
    }
    if cmd.document_object_key.starts_with("http://")
        || cmd.document_object_key.starts_with("https://")
        || cmd.document_object_key.starts_with('/')
    {
        return Err(AppError::validation("documentObjectKey must be a private bucket object key, not a URL"));
    }
    if cmd.document_object_key.trim().is_empty() {
        return Err(AppError::validation("documentObjectKey is required"));
    }
    Ok(())
}

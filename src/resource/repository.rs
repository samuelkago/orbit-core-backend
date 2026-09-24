use sqlx::PgExecutor;
use uuid::Uuid;

use super::model::{CreateResourceCmd, LearningResource, ResourceFilter, UpdateResourceCmd};
use crate::error::AppResult;

const COLUMNS: &str = "id, slug, source_title, description, preview_image_url, price_amount, currency, grade_id, subject_id, academic_year, school_term, resource_type, document_object_key, is_published, created_by, created_at, updated_at";

pub async fn insert<'e>(
    ex: impl PgExecutor<'e>,
    admin_id: Uuid,
    cmd: &CreateResourceCmd,
) -> AppResult<LearningResource> {
    Ok(sqlx::query_as::<_, LearningResource>(&format!(
        "INSERT INTO learning_resources (slug, source_title, description, preview_image_url, price_amount, currency, grade_id, subject_id, academic_year, school_term, resource_type, document_object_key, is_published, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14) RETURNING {COLUMNS}"
    )).bind(cmd.slug.as_ref().expect("validated slug")).bind(&cmd.source_title).bind(&cmd.description).bind(&cmd.preview_image_url).bind(cmd.price_amount)
      .bind(&cmd.currency).bind(cmd.grade_id).bind(cmd.subject_id).bind(cmd.academic_year).bind(cmd.school_term)
      .bind(&cmd.resource_type).bind(&cmd.document_object_key).bind(cmd.publish).bind(admin_id).fetch_one(ex).await?)
}

pub async fn update<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    cmd: &UpdateResourceCmd,
) -> AppResult<Option<LearningResource>> {
    Ok(sqlx::query_as::<_, LearningResource>(&format!(
        "UPDATE learning_resources SET slug=$2, source_title=$3, description=$4, preview_image_url=$5,
         price_amount=$6, currency=$7, grade_id=$8, subject_id=$9, academic_year=$10, school_term=$11,
         resource_type=$12, document_object_key=COALESCE($13, document_object_key), updated_at=NOW()
         WHERE id=$1 RETURNING {COLUMNS}"
    ))
    .bind(id)
    .bind(cmd.slug.as_ref().expect("validated slug"))
    .bind(&cmd.source_title)
    .bind(&cmd.description)
    .bind(&cmd.preview_image_url)
    .bind(cmd.price_amount)
    .bind(&cmd.currency)
    .bind(cmd.grade_id)
    .bind(cmd.subject_id)
    .bind(cmd.academic_year)
    .bind(cmd.school_term)
    .bind(&cmd.resource_type)
    .bind(&cmd.document_object_key)
    .fetch_optional(ex)
    .await?)
}

pub async fn get<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<LearningResource>> {
    Ok(sqlx::query_as::<_, LearningResource>(&format!("SELECT {COLUMNS} FROM learning_resources WHERE id = $1"))
        .bind(id)
        .fetch_optional(ex)
        .await?)
}

pub async fn get_by_slug<'e>(ex: impl PgExecutor<'e>, slug: &str) -> AppResult<Option<LearningResource>> {
    Ok(sqlx::query_as::<_, LearningResource>(&format!("SELECT {COLUMNS} FROM learning_resources WHERE slug = $1"))
        .bind(slug)
        .fetch_optional(ex)
        .await?)
}

pub async fn list<'e>(
    ex: impl PgExecutor<'e>,
    filter: ResourceFilter,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<LearningResource>> {
    Ok(sqlx::query_as::<_, LearningResource>(&format!(
        "SELECT {COLUMNS} FROM learning_resources
         WHERE ($1::uuid IS NULL OR grade_id = $1) AND ($2::uuid IS NULL OR subject_id = $2)
           AND ($3::smallint IS NULL OR academic_year = $3) AND ($4::smallint IS NULL OR school_term = $4)
           AND ($5::text IS NULL OR resource_type = $5)
           AND ($6::text IS NULL OR source_title ILIKE '%' || $6 || '%' OR description ILIKE '%' || $6 || '%')
           AND ($7::boolean IS NULL OR is_published = $7)
         ORDER BY academic_year DESC, created_at DESC LIMIT $8 OFFSET $9"
    ))
    .bind(filter.grade_id)
    .bind(filter.subject_id)
    .bind(filter.academic_year)
    .bind(filter.school_term)
    .bind(filter.resource_type)
    .bind(filter.search)
    .bind(filter.is_published)
    .bind(limit)
    .bind(offset)
    .fetch_all(ex)
    .await?)
}

pub async fn count<'e>(ex: impl PgExecutor<'e>, filter: ResourceFilter) -> AppResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COUNT(*) FROM learning_resources
         WHERE ($1::uuid IS NULL OR grade_id = $1) AND ($2::uuid IS NULL OR subject_id = $2)
           AND ($3::smallint IS NULL OR academic_year = $3) AND ($4::smallint IS NULL OR school_term = $4)
           AND ($5::text IS NULL OR resource_type = $5)
           AND ($6::text IS NULL OR source_title ILIKE '%' || $6 || '%' OR description ILIKE '%' || $6 || '%')
           AND ($7::boolean IS NULL OR is_published = $7)",
    )
    .bind(filter.grade_id)
    .bind(filter.subject_id)
    .bind(filter.academic_year)
    .bind(filter.school_term)
    .bind(filter.resource_type)
    .bind(filter.search)
    .bind(filter.is_published)
    .fetch_one(ex)
    .await?)
}

pub async fn publish<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<LearningResource>> {
    Ok(sqlx::query_as::<_, LearningResource>(&format!(
        "UPDATE learning_resources SET is_published = TRUE WHERE id = $1 RETURNING {COLUMNS}"
    ))
    .bind(id)
    .fetch_optional(ex)
    .await?)
}

pub async fn has_access<'e>(ex: impl PgExecutor<'e>, user_id: Uuid, resource_id: Uuid) -> AppResult<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM resource_entitlements WHERE user_id = $1 AND resource_id = $2
          ) OR EXISTS (
            SELECT 1
            FROM users u
            JOIN learning_resources r ON r.id = $2
            LEFT JOIN learner_profiles lp ON lp.user_id = u.id
            WHERE u.id = $1 AND u.premium_expires_at > NOW()
              AND (u.account_tier = 'premium'
                OR (u.account_tier = 'quiz_resources' AND lp.grade_id = r.grade_id))
          )",
    )
    .bind(user_id)
    .bind(resource_id)
    .fetch_one(ex)
    .await?)
}

pub async fn grant_access<'e>(
    ex: impl PgExecutor<'e>,
    user_id: Uuid,
    resource_id: Uuid,
    payment_id: Option<Uuid>,
) -> AppResult<()> {
    sqlx::query("INSERT INTO resource_entitlements (user_id, resource_id, payment_id) VALUES ($1,$2,$3) ON CONFLICT (user_id, resource_id) DO NOTHING")
        .bind(user_id).bind(resource_id).bind(payment_id).execute(ex).await?;
    Ok(())
}

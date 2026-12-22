// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use super::{
    Attribution, AttributionUpdate, Checksum, ImageFormat, Media, MediaId, MediaLicense,
    MediaStatus, MediaVariant, MediaVisibility, RemovalReason, RetainedMedia, VariantFormat,
    VariantName,
    blobs::{BlobGeneration, BlobKey, lock_current_blobs, register_blobs},
    moderation::ModeratedMediaFilter,
    processing::ProcessedImage,
};
use crate::queues::{AFTER_REPEATED_FAILURES, QueueBacklog, queue_backlog_columns};
use crate::{
    accounts::IdentityId,
    moderation::utc_timestamp,
    pagination::{EXPORT_PAGE_SIZE, ExportPage},
};

const MEDIA_UPLOADS_LOCK_NAMESPACE: i32 = 0x6d65_6469;
const MAX_LISTED_DRAFT_REFERENCES: i64 = 20;

macro_rules! select_media {
    ($tail:literal) => {
        concat!(
            "SELECT id, owner_id, status, visibility, content_type, byte_size, sha256, width,
                    height, description, creator, source_url, license, failure,
                    to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                        AS created_at,
                    to_char(released_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                        AS released_at,
                    to_char(published_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                        AS published_at,
                    (extract(epoch FROM published_at) * 1000000)::int8 AS published_at_micros
             FROM media ",
            $tail
        )
    };
}

#[derive(sqlx::FromRow)]
pub(super) struct UploadUsage {
    pub(super) stored_bytes: i64,
    pub(super) items: i64,
    pub(super) active_uploads: i64,
}

#[derive(sqlx::FromRow)]
struct MediaRow {
    id: MediaId,
    owner_id: IdentityId,
    status: String,
    visibility: String,
    content_type: Option<String>,
    byte_size: i64,
    sha256: Option<Vec<u8>>,
    width: Option<i32>,
    height: Option<i32>,
    description: String,
    creator: String,
    source_url: Option<String>,
    license: Option<String>,
    failure: Option<String>,
    created_at: String,
    released_at: Option<String>,
    published_at: Option<String>,
}

#[derive(sqlx::FromRow)]
struct PublicMediaRow {
    #[sqlx(flatten)]
    media: MediaRow,
    published_at_micros: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct OwnedVariantRow {
    media_id: MediaId,
    #[sqlx(flatten)]
    variant: VariantRow,
}

#[derive(sqlx::FromRow)]
pub(super) struct DeletionCandidate {
    pub(super) owner_id: IdentityId,
    pub(super) status: String,
    pub(super) visibility: String,
}

#[derive(sqlx::FromRow)]
struct VariantRow {
    name: String,
    content_type: String,
    width: i32,
    height: i32,
    byte_size: i64,
    sha256: Vec<u8>,
}

#[derive(sqlx::FromRow)]
struct StoredVariantRow {
    #[sqlx(flatten)]
    variant: VariantRow,
    generation: BlobGeneration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Completion {
    Completed,
    ClaimLost,
    BlobsRetired,
}

#[derive(sqlx::FromRow)]
pub(super) struct ClaimedMedia {
    pub(super) id: MediaId,
    pub(super) content_type: String,
    pub(super) byte_size: i64,
    pub(super) sha256: Vec<u8>,
    pub(super) attempts: i32,
}

#[derive(sqlx::FromRow)]
pub(super) struct PublicationCandidate {
    pub(super) id: MediaId,
    pub(super) owner_id: IdentityId,
    pub(super) status: String,
    pub(super) visibility: String,
    pub(super) released: bool,
    pub(super) license: Option<String>,
    pub(super) creator: String,
    pub(super) source_url: Option<String>,
    pub(super) used_in_articles: bool,
}

#[derive(sqlx::FromRow)]
pub(super) struct ReleaseCandidate {
    pub(super) status: String,
    pub(super) released: bool,
    pub(super) license: Option<String>,
    pub(super) creator: String,
    pub(super) source_url: Option<String>,
}

pub(super) async fn lock_owner_uploads(
    connection: &mut PgConnection,
    owner: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
        .bind(MEDIA_UPLOADS_LOCK_NAMESPACE)
        .bind(owner_lock_key(owner))
        .execute(connection)
        .await?;
    Ok(())
}

fn owner_lock_key(owner: IdentityId) -> i32 {
    let (high, low) = owner.as_uuid().as_u64_pair();
    let folded = high ^ low;
    (folded ^ (folded >> 32)) as i32
}

pub(super) async fn find_upload_usage(
    connection: &mut PgConnection,
    owner: IdentityId,
    stale_after: Duration,
) -> Result<UploadUsage, sqlx::Error> {
    sqlx::query_as(
        "SELECT COALESCE(sum(byte_size), 0)::BIGINT AS stored_bytes,
                count(*) AS items,
                count(*) FILTER (
                    WHERE status = 'uploading'
                      AND created_at > now() - make_interval(secs => $2)
                ) AS active_uploads
         FROM media
         WHERE owner_id = $1 AND status <> 'failed'",
    )
    .bind(owner)
    .bind(stale_after.as_secs_f64())
    .fetch_one(connection)
    .await
}

pub(super) async fn insert_upload(
    connection: &mut PgConnection,
    id: MediaId,
    owner: IdentityId,
    reserved_bytes: u64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO media (id, owner_id, status, byte_size)
         VALUES ($1, $2, 'uploading', $3)",
    )
    .bind(id)
    .bind(owner)
    .bind(to_i64(reserved_bytes))
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn complete_upload(
    db: &PgPool,
    id: MediaId,
    format: ImageFormat,
    byte_size: u64,
    checksum: Checksum,
) -> Result<bool, sqlx::Error> {
    let mut transaction = db.begin().await?;
    register_blobs(&mut *transaction, &[(checksum, byte_size)]).await?;
    let result = sqlx::query(
        "UPDATE media
         SET status = 'pending', content_type = $2, byte_size = $3, sha256 = $4,
             available_at = now(), updated_at = now()
         WHERE id = $1 AND status = 'uploading'",
    )
    .bind(id)
    .bind(format.content_type())
    .bind(to_i64(byte_size))
    .bind(checksum.as_bytes().as_slice())
    .execute(&mut *transaction)
    .await?;
    if result.rows_affected() != 1 {
        return Ok(false);
    }
    transaction.commit().await?;
    Ok(true)
}

pub(super) async fn delete_upload(db: &PgPool, id: MediaId) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM media WHERE id = $1 AND status = 'uploading'")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub(super) async fn find_media<'e>(
    executor: impl PgExecutor<'e>,
    id: MediaId,
) -> Result<Option<Media>, sqlx::Error> {
    let row: Option<MediaRow> = sqlx::query_as(select_media!("WHERE id = $1"))
        .bind(id)
        .fetch_optional(executor)
        .await?;
    Ok(row.and_then(media_from_row))
}

pub(super) async fn find_media_by_ids(
    db: &PgPool,
    ids: &[MediaId],
) -> Result<Vec<Media>, sqlx::Error> {
    let rows: Vec<MediaRow> = sqlx::query_as(select_media!("WHERE id = ANY($1)"))
        .bind(ids)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().filter_map(media_from_row).collect())
}

pub(super) async fn list_own_media(
    db: &PgPool,
    owner: IdentityId,
    status: Option<MediaStatus>,
    visibility: Option<MediaVisibility>,
    query: Option<&str>,
    before: Option<MediaId>,
    limit: i64,
) -> Result<Vec<Media>, sqlx::Error> {
    let rows: Vec<MediaRow> = sqlx::query_as(select_media!(
        "WHERE owner_id = $1
           AND ($2::TEXT IS NULL OR status = $2)
           AND ($3::TEXT IS NULL OR visibility = $3)
           AND ($4::TEXT IS NULL
                OR to_tsvector('simple', description || ' ' || creator)
                   @@ to_tsquery('simple', $4))
           AND id < $5
         ORDER BY id DESC
         LIMIT $6"
    ))
    .bind(owner)
    .bind(status.map(MediaStatus::as_str))
    .bind(visibility.map(MediaVisibility::as_str))
    .bind(query)
    .bind(before.map_or(Uuid::max(), MediaId::as_uuid))
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().filter_map(media_from_row).collect())
}

pub(super) async fn list_media_of_owner(
    db: &PgPool,
    owner: IdentityId,
    before: Option<MediaId>,
) -> Result<ExportPage<Media, MediaId>, sqlx::Error> {
    let rows: Vec<MediaRow> = sqlx::query_as(select_media!(
        "WHERE owner_id = $1 AND id < $2
         ORDER BY id DESC
         LIMIT $3"
    ))
    .bind(owner)
    .bind(before.map_or(Uuid::max(), MediaId::as_uuid))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(db)
    .await?;
    let media = rows
        .into_iter()
        .map(|row| {
            media_from_row(row).ok_or_else(|| sqlx::Error::Decode("stored media is invalid".into()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ExportPage::from_rows(media, |media| media.id))
}

pub(super) async fn list_public_media(
    db: &PgPool,
    before: Option<(i64, Uuid)>,
    limit: i64,
) -> Result<Vec<(Media, i64)>, sqlx::Error> {
    let rows: Vec<PublicMediaRow> = sqlx::query_as(select_media!(
        "WHERE status = 'ready' AND visibility = 'public'
           AND EXISTS (
               SELECT 1 FROM article_revision_media
               WHERE article_revision_media.media_id = media.id
           )
           AND (published_at, id) < (
               COALESCE('epoch'::timestamptz + $1 * interval '1 microsecond', 'infinity'),
               $2
           )
         ORDER BY media.published_at DESC, media.id DESC
         LIMIT $3"
    ))
    .bind(before.map(|(micros, _)| micros))
    .bind(before.map_or(Uuid::max(), |(_, id)| id))
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(public_media_from_rows(rows))
}

pub(super) async fn search_public_media(
    db: &PgPool,
    query: &str,
    before: Option<(i64, Uuid)>,
    limit: i64,
) -> Result<Vec<(Media, i64)>, sqlx::Error> {
    let rows: Vec<PublicMediaRow> = sqlx::query_as(select_media!(
        "WHERE status = 'ready' AND visibility = 'public'
           AND EXISTS (
               SELECT 1 FROM article_revision_media
               WHERE article_revision_media.media_id = media.id
           )
           AND to_tsvector('simple', description || ' ' || creator)
               @@ to_tsquery('simple', $1)
           AND (published_at, id) < (
               COALESCE('epoch'::timestamptz + $2 * interval '1 microsecond', 'infinity'),
               $3
           )
         ORDER BY media.published_at DESC, media.id DESC
         LIMIT $4"
    ))
    .bind(query)
    .bind(before.map(|(micros, _)| micros))
    .bind(before.map_or(Uuid::max(), |(_, id)| id))
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(public_media_from_rows(rows))
}

fn public_media_from_rows(rows: Vec<PublicMediaRow>) -> Vec<(Media, i64)> {
    rows.into_iter()
        .filter_map(|row| {
            let micros = row.published_at_micros?;
            Some((media_from_row(row.media)?, micros))
        })
        .collect()
}

pub(super) async fn find_variants_of(
    db: &PgPool,
    ids: &[MediaId],
) -> Result<Vec<(MediaId, MediaVariant)>, sqlx::Error> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows: Vec<OwnedVariantRow> = sqlx::query_as(
        "SELECT media_id, name, content_type, width, height, byte_size, sha256
         FROM media_variants
         WHERE media_id = ANY($1)",
    )
    .bind(ids)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| Some((row.media_id, variant_from_row(row.variant)?)))
        .collect())
}

pub(super) async fn find_variants<'e>(
    executor: impl PgExecutor<'e>,
    id: MediaId,
) -> Result<Vec<MediaVariant>, sqlx::Error> {
    let rows: Vec<VariantRow> = sqlx::query_as(
        "SELECT name, content_type, width, height, byte_size, sha256
         FROM media_variants
         WHERE media_id = $1",
    )
    .bind(id)
    .fetch_all(executor)
    .await?;
    let mut variants: Vec<MediaVariant> = rows.into_iter().filter_map(variant_from_row).collect();
    variants.sort_by_key(|variant| variant.name);
    Ok(variants)
}

pub(super) async fn find_variant(
    db: &PgPool,
    id: MediaId,
    name: VariantName,
) -> Result<Option<(MediaVariant, BlobKey)>, sqlx::Error> {
    let row: Option<StoredVariantRow> = sqlx::query_as(
        "SELECT name, content_type, width, height, media_variants.byte_size, sha256, generation
         FROM media_variants
         JOIN media_blobs USING (sha256)
         WHERE media_id = $1 AND name = $2",
    )
    .bind(id)
    .bind(name.as_str())
    .fetch_optional(db)
    .await?;
    Ok(row.and_then(|row| {
        let variant = variant_from_row(row.variant)?;
        let blob = BlobKey {
            checksum: variant.checksum,
            generation: row.generation,
        };
        Some((variant, blob))
    }))
}

pub(super) async fn update_attribution(
    db: &PgPool,
    id: MediaId,
    owner: IdentityId,
    update: &AttributionUpdate,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE media
         SET description = COALESCE($3, description),
             creator = COALESCE($4, creator),
             source_url = CASE WHEN $5 THEN $6 ELSE source_url END,
             license = CASE WHEN $7 THEN $8 ELSE license END,
             updated_at = now()
         WHERE id = $1 AND owner_id = $2 AND visibility = 'unpublished' AND status <> 'removed'
           AND released_at IS NULL",
    )
    .bind(id)
    .bind(owner)
    .bind(&update.description)
    .bind(&update.creator)
    .bind(update.source_url.is_some())
    .bind(update.source_url.clone().flatten())
    .bind(update.license.is_some())
    .bind(update.license.flatten().map(MediaLicense::key))
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn lock_release_candidate(
    connection: &mut PgConnection,
    id: MediaId,
    owner: IdentityId,
) -> Result<Option<ReleaseCandidate>, sqlx::Error> {
    sqlx::query_as(
        "SELECT status, released_at IS NOT NULL AS released, license, creator, source_url
         FROM media
         WHERE id = $1 AND owner_id = $2
         FOR NO KEY UPDATE",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(connection)
    .await
}

pub(super) async fn mark_released(
    connection: &mut PgConnection,
    id: MediaId,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE media SET released_at = now(), updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn withdraw_release(
    db: &PgPool,
    id: MediaId,
    owner: IdentityId,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE media SET released_at = NULL, updated_at = now()
         WHERE id = $1 AND owner_id = $2 AND visibility = 'unpublished' AND status <> 'removed'",
    )
    .bind(id)
    .bind(owner)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn claim_next_media(
    db: &PgPool,
    lease: Duration,
) -> Result<Option<ClaimedMedia>, sqlx::Error> {
    sqlx::query_as(
        "UPDATE media
         SET status = 'processing', attempts = attempts + 1,
             available_at = now() + make_interval(secs => $1), updated_at = now()
         WHERE id = (
             SELECT id FROM media
             WHERE status IN ('pending', 'processing') AND available_at <= now()
             ORDER BY available_at
             LIMIT 1
             FOR UPDATE SKIP LOCKED
         )
         RETURNING id, content_type, byte_size, sha256, attempts",
    )
    .bind(lease.as_secs_f64())
    .fetch_optional(db)
    .await
}

pub(super) async fn complete_processing(
    db: &PgPool,
    claim: &ClaimedMedia,
    processed: &ProcessedImage,
    blobs: &[BlobKey],
) -> Result<Completion, sqlx::Error> {
    let mut transaction = db.begin().await?;
    let updated = sqlx::query(
        "UPDATE media
         SET status = 'ready', width = $3, height = $4, updated_at = now()
         WHERE id = $1 AND attempts = $2 AND status = 'processing'",
    )
    .bind(claim.id)
    .bind(claim.attempts)
    .bind(to_i32(processed.width))
    .bind(to_i32(processed.height))
    .execute(&mut *transaction)
    .await?;
    if updated.rows_affected() != 1 {
        return Ok(Completion::ClaimLost);
    }
    if !lock_current_blobs(&mut transaction, blobs).await? {
        return Ok(Completion::BlobsRetired);
    }
    for variant in &processed.variants {
        sqlx::query(
            "INSERT INTO media_variants
                 (media_id, name, content_type, width, height, byte_size, sha256)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(claim.id)
        .bind(variant.name.as_str())
        .bind(variant.format.content_type())
        .bind(to_i32(variant.width))
        .bind(to_i32(variant.height))
        .bind(to_i64(variant.data.len() as u64))
        .bind(variant.checksum.as_bytes().as_slice())
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(Completion::Completed)
}

pub(super) async fn fail_processing(
    db: &PgPool,
    claim: &ClaimedMedia,
    failure: &str,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE media
         SET status = 'failed', failure = $3, updated_at = now()
         WHERE id = $1 AND attempts = $2 AND status = 'processing'",
    )
    .bind(claim.id)
    .bind(claim.attempts)
    .bind(failure)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn reschedule_processing(
    db: &PgPool,
    claim: &ClaimedMedia,
    delay: Duration,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE media
         SET status = 'pending', available_at = now() + make_interval(secs => $3),
             updated_at = now()
         WHERE id = $1 AND attempts = $2 AND status = 'processing'",
    )
    .bind(claim.id)
    .bind(claim.attempts)
    .bind(delay.as_secs_f64())
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn lock_publication_candidates(
    connection: &mut PgConnection,
    ids: &[Uuid],
) -> Result<Vec<PublicationCandidate>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, owner_id, status, visibility, released_at IS NOT NULL AS released, license,
                creator, source_url,
                EXISTS (
                    SELECT 1 FROM article_revision_media
                    WHERE article_revision_media.media_id = media.id
                ) AS used_in_articles
         FROM media
         WHERE id = ANY($1)
         ORDER BY id
         FOR NO KEY UPDATE",
    )
    .bind(ids)
    .fetch_all(connection)
    .await
}

pub(super) async fn find_revision_references(
    connection: &mut PgConnection,
    revisions: &[Uuid],
    ids: &[Uuid],
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT media_id FROM article_revision_media
         WHERE revision_id = ANY($1) AND media_id = ANY($2)",
    )
    .bind(revisions)
    .bind(ids)
    .fetch_all(connection)
    .await
}

pub(super) async fn publish_media(
    connection: &mut PgConnection,
    ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE media
         SET visibility = 'public', published_at = now(), updated_at = now()
         WHERE id = ANY($1) AND status = 'ready' AND released_at IS NOT NULL
           AND (visibility = 'unpublished' OR NOT EXISTS (
               SELECT 1 FROM article_revision_media
               WHERE article_revision_media.media_id = media.id
           ))",
    )
    .bind(ids)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn unpublish_unused_media(
    connection: &mut PgConnection,
    ids: &[MediaId],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE media
         SET visibility = 'unpublished', published_at = NULL, updated_at = now()
         WHERE id = ANY($1) AND visibility = 'public' AND status = 'ready'
           AND NOT EXISTS (
               SELECT 1 FROM article_revision_media
               WHERE article_revision_media.media_id = media.id
           )
           AND NOT EXISTS (
               SELECT 1 FROM profiles WHERE profiles.avatar_media_id = media.id
           )
           AND NOT EXISTS (
               SELECT 1 FROM profile_document_media
               JOIN profile_documents USING (identity_id)
               WHERE profile_document_media.media_id = media.id
                 AND profile_documents.visibility = 'public'
           )",
    )
    .bind(ids)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn insert_revision_references(
    connection: &mut PgConnection,
    revision: Uuid,
    ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO article_revision_media (revision_id, media_id)
         SELECT $1, unnest($2::UUID[])",
    )
    .bind(revision)
    .bind(ids)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn find_profile_references(
    connection: &mut PgConnection,
    profile: IdentityId,
) -> Result<Vec<MediaId>, sqlx::Error> {
    sqlx::query_scalar("SELECT media_id FROM profile_document_media WHERE identity_id = $1")
        .bind(profile)
        .fetch_all(connection)
        .await
}

pub(super) async fn delete_profile_references(
    connection: &mut PgConnection,
    profile: IdentityId,
    ids: &[MediaId],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM profile_document_media WHERE identity_id = $1 AND media_id = ANY($2)")
        .bind(profile)
        .bind(ids)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn insert_profile_references(
    connection: &mut PgConnection,
    profile: IdentityId,
    ids: &[MediaId],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO profile_document_media (identity_id, media_id)
         SELECT $1, unnest($2::UUID[])",
    )
    .bind(profile)
    .bind(ids)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn has_profile_document_references(
    connection: &mut PgConnection,
    id: MediaId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM profile_document_media WHERE media_id = $1)")
        .bind(id)
        .fetch_one(connection)
        .await
}

pub(super) async fn find_draft_references(
    connection: &mut PgConnection,
    draft: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT media_id FROM document_draft_media WHERE draft_id = $1")
        .bind(draft)
        .fetch_all(connection)
        .await
}

pub(super) async fn find_referenceable_draft_media(
    connection: &mut PgConnection,
    owner: IdentityId,
    ids: &[Uuid],
    retained: RetainedMedia,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let retained_revision = match retained {
        RetainedMedia::ArticleRevision(revision) => Some(revision),
        RetainedMedia::None | RetainedMedia::OwnProfileDocument => None,
    };
    sqlx::query_scalar(
        "SELECT id FROM media
         WHERE id = ANY($1)
           AND (
               (owner_id = $2 AND status IN ('uploading', 'pending', 'processing', 'ready'))
               OR (
                   visibility = 'public' AND status = 'ready'
                   AND EXISTS (
                       SELECT 1 FROM article_revision_media
                       WHERE article_revision_media.media_id = media.id
                   )
               )
               OR (
                   $3 AND EXISTS (
                       SELECT 1 FROM profile_document_media
                       WHERE profile_document_media.media_id = media.id
                         AND profile_document_media.identity_id = $2
                   )
               )
               OR EXISTS (
                   SELECT 1 FROM article_revision_media
                   WHERE article_revision_media.media_id = media.id
                     AND article_revision_media.revision_id = $4
               )
           )
         ORDER BY id
         FOR KEY SHARE",
    )
    .bind(ids)
    .bind(owner)
    .bind(retained == RetainedMedia::OwnProfileDocument)
    .bind(retained_revision)
    .fetch_all(connection)
    .await
}

pub(super) async fn delete_draft_references(
    connection: &mut PgConnection,
    draft: Uuid,
    ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM document_draft_media WHERE draft_id = $1 AND media_id = ANY($2)")
        .bind(draft)
        .bind(ids)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn insert_draft_references(
    connection: &mut PgConnection,
    draft: Uuid,
    ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO document_draft_media (draft_id, media_id)
         SELECT $1, unnest($2::UUID[])",
    )
    .bind(draft)
    .bind(ids)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn lock_media_owner(
    connection: &mut PgConnection,
    id: MediaId,
) -> Result<Option<(IdentityId, String)>, sqlx::Error> {
    sqlx::query_as("SELECT owner_id, status FROM media WHERE id = $1 FOR NO KEY UPDATE")
        .bind(id)
        .fetch_optional(connection)
        .await
}

pub(super) async fn mark_removed(
    connection: &mut PgConnection,
    id: MediaId,
    reason: RemovalReason,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE media
         SET status = 'removed', removal_reason = $2, removed_at = now(), failure = NULL,
             updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(reason.as_str())
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn mark_removed_by_replay(
    connection: &mut PgConnection,
    id: MediaId,
    reason: RemovalReason,
    removed_at: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE media
         SET byte_size = CASE WHEN status = 'uploading' THEN 0 ELSE byte_size END,
             status = 'removed', removal_reason = $2, removed_at = $3::timestamptz,
             failure = NULL, updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(reason.as_str())
    .bind(removed_at)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn lock_deletion_candidate(
    connection: &mut PgConnection,
    id: MediaId,
) -> Result<Option<DeletionCandidate>, sqlx::Error> {
    sqlx::query_as("SELECT owner_id, status, visibility FROM media WHERE id = $1 FOR UPDATE")
        .bind(id)
        .fetch_optional(connection)
        .await
}

pub(super) async fn has_revision_references(
    connection: &mut PgConnection,
    id: MediaId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM article_revision_media WHERE media_id = $1)")
        .bind(id)
        .fetch_one(connection)
        .await
}

pub(super) async fn find_referencing_drafts(
    connection: &mut PgConnection,
    id: MediaId,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT draft_id FROM document_draft_media
         WHERE media_id = $1
         ORDER BY draft_id
         LIMIT $2",
    )
    .bind(id)
    .bind(MAX_LISTED_DRAFT_REFERENCES)
    .fetch_all(connection)
    .await
}

pub(super) async fn delete_media(
    connection: &mut PgConnection,
    id: MediaId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM media WHERE id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn delete_stale_uploads(
    db: &PgPool,
    older_than: Duration,
    limit: i64,
) -> Result<Vec<MediaId>, sqlx::Error> {
    let mut transaction = db.begin().await?;
    let candidates: Vec<MediaId> = sqlx::query_scalar(
        "SELECT id FROM media
         WHERE status = 'uploading' AND created_at < now() - make_interval(secs => $1)
           AND NOT EXISTS (
               SELECT 1 FROM document_draft_media WHERE document_draft_media.media_id = media.id
           )
         ORDER BY id
         LIMIT $2
         FOR UPDATE SKIP LOCKED",
    )
    .bind(older_than.as_secs_f64())
    .bind(limit)
    .fetch_all(&mut *transaction)
    .await?;
    let deleted = delete_unreferenced_by_drafts(&mut transaction, &candidates).await?;
    transaction.commit().await?;
    Ok(deleted)
}

pub(super) async fn delete_failed_media(
    db: &PgPool,
    older_than: Duration,
    limit: i64,
) -> Result<u64, sqlx::Error> {
    let mut transaction = db.begin().await?;
    let candidates: Vec<MediaId> = sqlx::query_scalar(
        "SELECT id FROM media
         WHERE status = 'failed' AND updated_at < now() - make_interval(secs => $1)
           AND NOT EXISTS (
               SELECT 1 FROM document_draft_media WHERE document_draft_media.media_id = media.id
           )
         ORDER BY id
         LIMIT $2
         FOR UPDATE SKIP LOCKED",
    )
    .bind(older_than.as_secs_f64())
    .bind(limit)
    .fetch_all(&mut *transaction)
    .await?;
    let deleted = delete_unreferenced_by_drafts(&mut transaction, &candidates).await?;
    transaction.commit().await?;
    Ok(deleted.len() as u64)
}

async fn delete_unreferenced_by_drafts(
    connection: &mut PgConnection,
    candidates: &[MediaId],
) -> Result<Vec<MediaId>, sqlx::Error> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    sqlx::query_scalar(
        "DELETE FROM media
         WHERE id = ANY($1)
           AND NOT EXISTS (
               SELECT 1 FROM document_draft_media WHERE document_draft_media.media_id = media.id
           )
         RETURNING id",
    )
    .bind(candidates)
    .fetch_all(connection)
    .await
}

pub(super) async fn find_staged_media(
    db: &PgPool,
    ids: &[Uuid],
) -> Result<Vec<MediaId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM media
         WHERE id = ANY($1) AND status IN ('uploading', 'pending', 'processing')",
    )
    .bind(ids)
    .fetch_all(db)
    .await
}

fn media_from_row(row: MediaRow) -> Option<Media> {
    let status = MediaStatus::parse(&row.status)?;
    let visibility = MediaVisibility::parse(&row.visibility)?;
    let content_type = match row.content_type.as_deref() {
        Some(value) => Some(ImageFormat::from_content_type(value)?.content_type()),
        None => None,
    };
    let sha256 = match row.sha256.as_deref() {
        Some(bytes) => Some(Checksum::from_slice(bytes)?),
        None => None,
    };
    Some(Media {
        id: row.id,
        owner_id: row.owner_id,
        status,
        visibility,
        content_type,
        byte_size: u64::try_from(row.byte_size).ok()?,
        sha256,
        width: row.width.and_then(|width| u32::try_from(width).ok()),
        height: row.height.and_then(|height| u32::try_from(height).ok()),
        attribution: Attribution {
            description: row.description,
            creator: row.creator,
            source_url: row.source_url,
            license_url: row
                .license
                .as_deref()
                .and_then(MediaLicense::parse)
                .map(MediaLicense::url),
            license: row.license,
        },
        variants: Vec::new(),
        failure: row.failure,
        created_at: row.created_at,
        released_at: row.released_at,
        published_at: row.published_at,
    })
}

fn variant_from_row(row: VariantRow) -> Option<MediaVariant> {
    let format = match row.content_type.as_str() {
        "image/jpeg" => VariantFormat::Jpeg,
        "image/webp" => VariantFormat::Webp,
        _ => return None,
    };
    Some(MediaVariant {
        name: VariantName::parse(&row.name)?,
        content_type: format.content_type(),
        width: u32::try_from(row.width).ok()?,
        height: u32::try_from(row.height).ok()?,
        byte_size: u64::try_from(row.byte_size).ok()?,
        checksum: Checksum::from_slice(&row.sha256)?,
    })
}

fn to_i64(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn to_i32(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

#[derive(sqlx::FromRow)]
pub(super) struct ModeratedMediaRow {
    pub(super) id: Uuid,
    pub(super) owner_id: Uuid,
    pub(super) owner_username: String,
    pub(super) status: String,
    pub(super) visibility: String,
    pub(super) released: bool,
    pub(super) created_at: String,
    pub(super) removed_at: Option<String>,
    pub(super) removal_reason: Option<String>,
    pub(super) byte_size: i64,
    pub(super) content_type: Option<String>,
    pub(super) width: Option<i32>,
    pub(super) height: Option<i32>,
    pub(super) revisions: i64,
    pub(super) articles: i64,
    pub(super) profiles: i64,
}

pub(super) async fn list_media_for_moderation(
    db: &PgPool,
    filter: &ModeratedMediaFilter,
    before: Uuid,
    limit: i64,
    counted_revisions: i64,
) -> Result<Vec<ModeratedMediaRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT media.id,
                media.owner_id,
                identities.username AS owner_username,
                media.status,
                media.visibility,
                media.released_at IS NOT NULL AS released, ",
        utc_timestamp!("media.created_at"),
        " AS created_at, ",
        utc_timestamp!("media.removed_at"),
        " AS removed_at,
                media.removal_reason,
                media.byte_size,
                media.content_type,
                media.width,
                media.height,
                revision_usage.revisions,
                revision_usage.articles,
                profile_usage.profiles
         FROM (
             SELECT *
             FROM media
             WHERE ($1::uuid IS NULL OR owner_id = $1)
                 AND ($2::text IS NULL OR status = $2)
                 AND ($3::text IS NULL OR visibility = $3)
                 AND id < $4
             ORDER BY id DESC
             LIMIT $5
         ) AS media
         JOIN identities ON identities.id = media.owner_id
         CROSS JOIN LATERAL (
             SELECT count(*) AS revisions, count(DISTINCT used.article_id) AS articles
             FROM (
                 SELECT article_revision_media.revision_id
                 FROM article_revision_media
                 WHERE article_revision_media.media_id = media.id
                 ORDER BY article_revision_media.revision_id DESC
                 LIMIT $6
             ) AS newest
             JOIN article_revisions AS used ON used.id = newest.revision_id
         ) AS revision_usage
         CROSS JOIN LATERAL (
             SELECT count(*) AS profiles
             FROM (
                 SELECT identity_id FROM profiles WHERE avatar_media_id = media.id
                 UNION
                 SELECT identity_id FROM profile_document_media WHERE media_id = media.id
             ) AS users
         ) AS profile_usage
         ORDER BY media.id DESC"
    ))
    .bind(filter.owner)
    .bind(filter.status.map(MediaStatus::as_str))
    .bind(filter.visibility.map(MediaVisibility::as_str))
    .bind(before)
    .bind(limit)
    .bind(counted_revisions + 1)
    .fetch_all(db)
    .await
}

pub(crate) async fn media_processing_backlog(db: &PgPool) -> Result<QueueBacklog, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        queue_backlog_columns!("available_at"),
        " FROM media
         WHERE status IN ('pending', 'processing')"
    ))
    .bind(AFTER_REPEATED_FAILURES)
    .fetch_one(db)
    .await
}

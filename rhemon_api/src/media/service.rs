// SPDX-License-Identifier: AGPL-3.0-only

use axum::body::{Body, Bytes};
use http_body_util::BodyExt;
use rhemon_core::document::{Document, NodeKind};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use tower_http::timeout::TimeoutError;
use uuid::Uuid;

use super::{
    AttributionUpdate, Checksum, ImageFormat, Media, MediaId, MediaState, MediaStatus,
    MediaStorage, MediaVariant, MediaVisibility, ReleaseRequirementError, RemovalReason,
    VariantName,
    blobs::BlobKey,
    repository::{self, PublicationCandidate},
    storage::StorageError,
    validation::check_release_requirements,
};
use crate::{
    accounts::IdentityId,
    audit::{AuditEvent, record_audit_event},
    permissions::{Permission, RoleError, authorize, authorize_in_transaction},
    redactions::is_redaction_case_reference,
};

#[derive(Debug, thiserror::Error)]
pub enum UploadMediaError {
    #[error("the upload is larger than the maximum of {max_bytes} bytes")]
    TooLarge { max_bytes: u64 },
    #[error("the file is not a JPEG, PNG or WebP image matching its content type")]
    UnsupportedType,
    #[error("the media quota of the account is exhausted")]
    QuotaExceeded(QuotaUsage),
    #[error("too many uploads are in progress for this account")]
    TooManyUploads,
    #[error("too many uploads are in progress")]
    Busy,
    #[error("the upload took too long")]
    TimedOut,
    #[error("the upload could not be read")]
    InterruptedBody,
    #[error("the upload expired before it completed")]
    Expired,
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, Clone, Copy)]
pub struct QuotaUsage {
    pub used_bytes: u64,
    pub quota_bytes: u64,
    pub items: u64,
    pub quota_items: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum FindMediaError {
    #[error("the media does not exist")]
    NotFound,
    #[error("the media has been removed")]
    Removed,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateAttributionError {
    #[error("the media does not exist")]
    NotFound,
    #[error("the media has been removed")]
    Removed,
    #[error("the attribution of published media cannot be changed")]
    Published,
    #[error("the media is released for publication; withdraw the release to change it")]
    Released,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum ReleaseMediaError {
    #[error("the media does not exist")]
    NotFound,
    #[error("the media has been removed")]
    Removed,
    #[error("the media is not processed yet")]
    NotReady,
    #[error("the media is already published")]
    Published,
    #[error(transparent)]
    Requirement(#[from] ReleaseRequirementError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum RemoveMediaError {
    #[error("you do not have the permissions required for this action")]
    PermissionDenied,
    #[error(
        "the case reference must have 1 to 100 characters of A-Z, a-z, 0-9, dot, underscore or hyphen"
    )]
    InvalidCaseReference,
    #[error("the media does not exist")]
    NotFound,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum MediaReferenceError {
    #[error("the document references media that does not exist or is not available")]
    Unavailable(MediaId),
    #[error("the document references media that is not ready yet")]
    NotReady(MediaId),
    #[error("the document references media that is not released for publication")]
    NotReleased(MediaId),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<RoleError> for RemoveMediaError {
    fn from(error: RoleError) -> Self {
        match error {
            RoleError::Database(error) => Self::Database(error),
            _ => Self::PermissionDenied,
        }
    }
}

pub struct VariantLocation {
    pub variant: MediaVariant,
    pub(super) blob: BlobKey,
    pub public: bool,
}

pub async fn upload_media(
    db: &PgPool,
    media: &MediaState,
    owner: IdentityId,
    format: ImageFormat,
    declared_length: Option<u64>,
    body: Body,
) -> Result<Media, UploadMediaError> {
    let max_bytes = media.settings.max_upload_bytes;
    let limit = declared_length.unwrap_or(max_bytes);
    if limit > max_bytes {
        return Err(UploadMediaError::TooLarge { max_bytes });
    }
    let _permit = media.begin_upload().map_err(|_| UploadMediaError::Busy)?;
    let id = reserve_upload(db, media, owner, limit).await?;
    let mut pending = PendingUpload::new(db, &media.storage, id);

    let received = tokio::time::timeout(
        media.settings.upload_timeout,
        receive_upload(body, format, limit, max_bytes),
    )
    .await
    .unwrap_or(Err(UploadMediaError::TimedOut));
    let result = match received {
        Ok((data, checksum)) => store_upload(db, media, id, format, data, checksum).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(()) => {
            pending.complete();
            media.wake_processing();
            find_owned_media(db, id).await
        }
        Err(error) => {
            pending.discard().await;
            Err(error)
        }
    }
}

async fn reserve_upload(
    db: &PgPool,
    media: &MediaState,
    owner: IdentityId,
    reserved_bytes: u64,
) -> Result<MediaId, UploadMediaError> {
    let settings = &media.settings;
    let mut transaction = db.begin().await?;
    repository::lock_owner_uploads(&mut transaction, owner).await?;
    let usage =
        repository::find_upload_usage(&mut transaction, owner, settings.stale_upload_age()).await?;
    if usage.active_uploads >= i64::from(settings.account_upload_concurrency) {
        return Err(UploadMediaError::TooManyUploads);
    }
    let used_bytes = u64::try_from(usage.stored_bytes).unwrap_or(u64::MAX);
    let items = u64::try_from(usage.items).unwrap_or(u64::MAX);
    if items >= u64::from(settings.quota_items)
        || used_bytes.saturating_add(reserved_bytes) > settings.quota_bytes
    {
        return Err(UploadMediaError::QuotaExceeded(QuotaUsage {
            used_bytes,
            quota_bytes: settings.quota_bytes,
            items,
            quota_items: u64::from(settings.quota_items),
        }));
    }
    let id = MediaId::generate();
    repository::insert_upload(&mut transaction, id, owner, reserved_bytes).await?;
    transaction.commit().await?;
    Ok(id)
}

async fn receive_upload(
    mut body: Body,
    format: ImageFormat,
    limit: u64,
    max_bytes: u64,
) -> Result<(Bytes, Checksum), UploadMediaError> {
    let capacity = usize::try_from(limit.min(max_bytes)).unwrap_or(0);
    let mut data = Vec::with_capacity(capacity);
    let mut hasher = Sha256::new();
    let mut checked_signature = false;
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|error| {
            if error.into_inner().is::<TimeoutError>() {
                UploadMediaError::TimedOut
            } else {
                UploadMediaError::InterruptedBody
            }
        })?;
        let Ok(chunk) = frame.into_data() else {
            continue;
        };
        if (data.len() + chunk.len()) as u64 > limit {
            return Err(UploadMediaError::TooLarge { max_bytes });
        }
        hasher.update(&chunk);
        data.extend_from_slice(&chunk);
        if !checked_signature && data.len() >= ImageFormat::signature_length() {
            check_signature(&data, format)?;
            checked_signature = true;
        }
    }
    if !checked_signature {
        check_signature(&data, format)?;
    }
    Ok((Bytes::from(data), Checksum::from_digest(hasher)))
}

fn check_signature(data: &[u8], format: ImageFormat) -> Result<(), UploadMediaError> {
    if ImageFormat::sniff(data) == Some(format) {
        Ok(())
    } else {
        Err(UploadMediaError::UnsupportedType)
    }
}

async fn store_upload(
    db: &PgPool,
    media: &MediaState,
    id: MediaId,
    format: ImageFormat,
    data: Bytes,
    checksum: Checksum,
) -> Result<(), UploadMediaError> {
    let byte_size = data.len() as u64;
    media.storage.put_staging(id, data).await?;
    if repository::complete_upload(db, id, format, byte_size, checksum).await? {
        Ok(())
    } else {
        Err(UploadMediaError::Expired)
    }
}

struct PendingUpload {
    db: PgPool,
    storage: MediaStorage,
    id: MediaId,
    active: bool,
}

impl PendingUpload {
    fn new(db: &PgPool, storage: &MediaStorage, id: MediaId) -> Self {
        Self {
            db: db.clone(),
            storage: storage.clone(),
            id,
            active: true,
        }
    }

    fn complete(&mut self) {
        self.active = false;
    }

    async fn discard(mut self) {
        self.active = false;
        discard_upload(&self.db, &self.storage, self.id).await;
    }
}

impl Drop for PendingUpload {
    fn drop(&mut self) {
        if !self.active {
            return;
        }
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let (db, storage, id) = (self.db.clone(), self.storage.clone(), self.id);
            runtime.spawn(async move { discard_upload(&db, &storage, id).await });
        }
    }
}

async fn discard_upload(db: &PgPool, storage: &MediaStorage, id: MediaId) {
    if let Err(error) = storage.delete_staging(id).await {
        tracing::warn!(%error, media_id = %id, "failed to delete a staged upload");
    }
    if let Err(error) = repository::delete_upload(db, id).await {
        tracing::warn!(%error, media_id = %id, "failed to delete an unfinished upload");
    }
}

pub async fn find_media(
    db: &PgPool,
    id: MediaId,
    viewer: Option<IdentityId>,
) -> Result<Media, FindMediaError> {
    let mut connection = db.acquire().await?;
    find_visible_media(&mut connection, id, viewer).await
}

pub(crate) async fn find_visible_media(
    connection: &mut PgConnection,
    id: MediaId,
    viewer: Option<IdentityId>,
) -> Result<Media, FindMediaError> {
    let mut media = repository::find_media(&mut *connection, id)
        .await?
        .ok_or(FindMediaError::NotFound)?;
    check_access(&media, viewer)?;
    if media.status == MediaStatus::Ready {
        media.variants = repository::find_variants(&mut *connection, id).await?;
    }
    Ok(media)
}

pub async fn find_variant(
    db: &PgPool,
    id: MediaId,
    name: VariantName,
    viewer: Option<IdentityId>,
) -> Result<VariantLocation, FindMediaError> {
    let media = repository::find_media(db, id)
        .await?
        .ok_or(FindMediaError::NotFound)?;
    check_access(&media, viewer)?;
    if media.status != MediaStatus::Ready {
        return Err(FindMediaError::NotFound);
    }
    let (variant, blob) = repository::find_variant(db, id, name)
        .await?
        .ok_or(FindMediaError::NotFound)?;
    Ok(VariantLocation {
        variant,
        blob,
        public: media.visibility == MediaVisibility::Public,
    })
}

pub(super) fn check_access(
    media: &Media,
    viewer: Option<IdentityId>,
) -> Result<(), FindMediaError> {
    let owned = viewer == Some(media.owner_id);
    let public = media.visibility == MediaVisibility::Public;
    match media.status {
        MediaStatus::Removed if public || owned => Err(FindMediaError::Removed),
        MediaStatus::Removed => Err(FindMediaError::NotFound),
        _ if public || owned => Ok(()),
        _ => Err(FindMediaError::NotFound),
    }
}

async fn find_owned_media(db: &PgPool, id: MediaId) -> Result<Media, UploadMediaError> {
    repository::find_media(db, id)
        .await?
        .ok_or(UploadMediaError::Expired)
}

pub async fn update_media_attribution(
    db: &PgPool,
    id: MediaId,
    owner: IdentityId,
    update: &AttributionUpdate,
) -> Result<Media, UpdateAttributionError> {
    let updated = repository::update_attribution(db, id, owner, update).await?;
    let media = repository::find_media(db, id)
        .await?
        .filter(|media| media.owner_id == owner)
        .ok_or(UpdateAttributionError::NotFound)?;
    if updated {
        return find_media(db, id, Some(owner))
            .await
            .map_err(|error| match error {
                FindMediaError::Database(error) => UpdateAttributionError::Database(error),
                FindMediaError::NotFound => UpdateAttributionError::NotFound,
                FindMediaError::Removed => UpdateAttributionError::Removed,
            });
    }
    if media.status == MediaStatus::Removed {
        return Err(UpdateAttributionError::Removed);
    }
    if media.visibility == MediaVisibility::Public {
        return Err(UpdateAttributionError::Published);
    }
    Err(UpdateAttributionError::Released)
}

pub async fn release_media(
    db: &PgPool,
    id: MediaId,
    owner: IdentityId,
) -> Result<Media, ReleaseMediaError> {
    let mut transaction = db.begin().await?;
    let candidate = repository::lock_release_candidate(&mut transaction, id, owner)
        .await?
        .ok_or(ReleaseMediaError::NotFound)?;
    match MediaStatus::parse(&candidate.status) {
        Some(MediaStatus::Removed) => return Err(ReleaseMediaError::Removed),
        Some(MediaStatus::Ready) => {}
        _ => return Err(ReleaseMediaError::NotReady),
    }
    if !candidate.released {
        check_release_requirements(
            candidate.license.as_deref(),
            &candidate.creator,
            candidate.source_url.as_deref(),
        )?;
        repository::mark_released(&mut transaction, id).await?;
    }
    transaction.commit().await?;
    find_released_media(db, id, owner).await
}

pub async fn withdraw_media_release(
    db: &PgPool,
    id: MediaId,
    owner: IdentityId,
) -> Result<Media, ReleaseMediaError> {
    if !repository::withdraw_release(db, id, owner).await? {
        let media = repository::find_media(db, id)
            .await?
            .filter(|media| media.owner_id == owner)
            .ok_or(ReleaseMediaError::NotFound)?;
        return Err(if media.status == MediaStatus::Removed {
            ReleaseMediaError::Removed
        } else {
            ReleaseMediaError::Published
        });
    }
    find_released_media(db, id, owner).await
}

async fn find_released_media(
    db: &PgPool,
    id: MediaId,
    owner: IdentityId,
) -> Result<Media, ReleaseMediaError> {
    find_media(db, id, Some(owner))
        .await
        .map_err(|error| match error {
            FindMediaError::Database(error) => ReleaseMediaError::Database(error),
            FindMediaError::NotFound => ReleaseMediaError::NotFound,
            FindMediaError::Removed => ReleaseMediaError::Removed,
        })
}

pub async fn remove_media(
    db: &PgPool,
    actor: IdentityId,
    id: MediaId,
    reason: RemovalReason,
    case_reference: Option<&str>,
) -> Result<(), RemoveMediaError> {
    authorize(db, actor, &[Permission::MediaRemove]).await?;
    if !case_reference.is_none_or(is_redaction_case_reference) {
        return Err(RemoveMediaError::InvalidCaseReference);
    }
    let mut transaction = db.begin().await?;
    authorize_in_transaction(&mut transaction, actor, &[Permission::MediaRemove]).await?;
    remove_media_in_transaction(&mut transaction, actor, id, reason, case_reference).await?;
    transaction.commit().await?;
    Ok(())
}

pub(crate) async fn remove_media_in_transaction(
    connection: &mut PgConnection,
    actor: IdentityId,
    id: MediaId,
    reason: RemovalReason,
    case_reference: Option<&str>,
) -> Result<bool, RemoveMediaError> {
    let (owner, status) = repository::lock_media_owner(connection, id)
        .await?
        .ok_or(RemoveMediaError::NotFound)?;
    if MediaStatus::parse(&status) == Some(MediaStatus::Removed) {
        crate::redactions::enqueue_media_removal_entry(connection, id.as_uuid()).await?;
        return Ok(false);
    }
    repository::mark_removed(connection, id, reason).await?;
    crate::redactions::enqueue_media_removal_entry(connection, id.as_uuid()).await?;
    let mut details = json!({
        "reason": reason.as_str(),
        "owner_id": owner,
    });
    if let Some(case_reference) = case_reference {
        details["case_reference"] = json!(case_reference);
    }
    record_audit_event(
        connection,
        AuditEvent {
            actor: Some(actor),
            action: "media.removed",
            target_type: "media",
            target_id: id.as_uuid(),
            details,
        },
    )
    .await?;
    Ok(true)
}

pub(crate) async fn replay_media_removal(
    connection: &mut PgConnection,
    actor: Option<IdentityId>,
    id: MediaId,
    reason: RemovalReason,
    removed_at: &str,
) -> Result<bool, sqlx::Error> {
    let Some((owner, status)) = repository::lock_media_owner(connection, id).await? else {
        return Ok(false);
    };
    if MediaStatus::parse(&status) == Some(MediaStatus::Removed) {
        return Ok(false);
    }
    repository::mark_removed_by_replay(connection, id, reason, removed_at).await?;
    record_audit_event(
        connection,
        AuditEvent {
            actor,
            action: "media.removed",
            target_type: "media",
            target_id: id.as_uuid(),
            details: json!({
                "reason": reason.as_str(),
                "owner_id": owner,
                "replay_of": id.as_uuid(),
                "source": "command_line",
            }),
        },
    )
    .await?;
    Ok(true)
}

pub(crate) fn referenced_media(document: &Document) -> Vec<Uuid> {
    document
        .nodes()
        .values()
        .filter_map(|node| match node.kind {
            NodeKind::Figure { media, .. } => Some(media.as_uuid()),
            _ => None,
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RetainedMedia {
    None,
    OwnProfileDocument,
    ArticleRevision(Uuid),
}

pub(crate) async fn replace_draft_media(
    connection: &mut PgConnection,
    draft: Uuid,
    owner: IdentityId,
    media: &[Uuid],
    retained: RetainedMedia,
) -> Result<(), MediaReferenceError> {
    let mut wanted = media.to_vec();
    wanted.sort_unstable();
    wanted.dedup();
    let existing = repository::find_draft_references(connection, draft).await?;
    let added: Vec<Uuid> = wanted
        .iter()
        .filter(|id| !existing.contains(id))
        .copied()
        .collect();
    let dropped: Vec<Uuid> = existing
        .iter()
        .filter(|id| wanted.binary_search(id).is_err())
        .copied()
        .collect();

    if !added.is_empty() {
        let referenceable =
            repository::find_referenceable_draft_media(connection, owner, &added, retained).await?;
        if let Some(missing) = added.iter().find(|id| !referenceable.contains(id)) {
            return Err(MediaReferenceError::Unavailable(MediaId::from(*missing)));
        }
    }
    if !dropped.is_empty() {
        repository::delete_draft_references(connection, draft, &dropped).await?;
    }
    if !added.is_empty() {
        repository::insert_draft_references(connection, draft, &added).await?;
    }
    Ok(())
}

pub(crate) async fn attach_revision_media(
    connection: &mut PgConnection,
    revision: Uuid,
    base_revision: Option<Uuid>,
    author: IdentityId,
    media: &[Uuid],
) -> Result<(), MediaReferenceError> {
    let ids = sorted_unique(media);
    if ids.is_empty() {
        return Ok(());
    }
    let candidates = repository::lock_publication_candidates(connection, &ids).await?;
    attach_locked_media(
        connection,
        revision,
        base_revision.as_slice(),
        author,
        &ids,
        &candidates,
    )
    .await
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum RestoredMediaError {
    #[error("the restored revision references media that has been removed")]
    Removed(Vec<MediaId>),
    #[error(transparent)]
    Reference(#[from] MediaReferenceError),
}

impl From<sqlx::Error> for RestoredMediaError {
    fn from(error: sqlx::Error) -> Self {
        Self::Reference(MediaReferenceError::Database(error))
    }
}

pub(crate) async fn attach_restored_revision_media(
    connection: &mut PgConnection,
    revision: Uuid,
    restored_revision: Uuid,
    author: IdentityId,
    media: &[Uuid],
) -> Result<(), RestoredMediaError> {
    let ids = sorted_unique(media);
    if ids.is_empty() {
        return Ok(());
    }
    let candidates = repository::lock_publication_candidates(connection, &ids).await?;
    let removed: Vec<MediaId> = candidates
        .iter()
        .filter(|candidate| MediaStatus::parse(&candidate.status) == Some(MediaStatus::Removed))
        .map(|candidate| candidate.id)
        .collect();
    if !removed.is_empty() {
        return Err(RestoredMediaError::Removed(removed));
    }
    attach_locked_media(
        connection,
        revision,
        &[restored_revision],
        author,
        &ids,
        &candidates,
    )
    .await?;
    Ok(())
}

pub(crate) async fn attach_reverted_revision_media(
    connection: &mut PgConnection,
    revision: Uuid,
    base_revision: Uuid,
    source_revision: Uuid,
    author: IdentityId,
    base_media: &[Uuid],
    media: &[Uuid],
) -> Result<(), RestoredMediaError> {
    let ids = sorted_unique(media);
    if ids.is_empty() {
        return Ok(());
    }
    let candidates = repository::lock_publication_candidates(connection, &ids).await?;
    let removed: Vec<MediaId> = candidates
        .iter()
        .filter(|candidate| {
            MediaStatus::parse(&candidate.status) == Some(MediaStatus::Removed)
                && !base_media.contains(&candidate.id.as_uuid())
        })
        .map(|candidate| candidate.id)
        .collect();
    if !removed.is_empty() {
        return Err(RestoredMediaError::Removed(removed));
    }
    attach_locked_media(
        connection,
        revision,
        &[base_revision, source_revision],
        author,
        &ids,
        &candidates,
    )
    .await?;
    Ok(())
}

fn sorted_unique(media: &[Uuid]) -> Vec<Uuid> {
    let mut ids = media.to_vec();
    ids.sort_unstable();
    ids.dedup();
    ids
}

async fn attach_locked_media(
    connection: &mut PgConnection,
    revision: Uuid,
    inherited_from: &[Uuid],
    author: IdentityId,
    ids: &[Uuid],
    candidates: &[PublicationCandidate],
) -> Result<(), MediaReferenceError> {
    let mut to_publish = Vec::new();
    let mut unresolved = Vec::new();
    for id in ids {
        let candidate = candidates
            .iter()
            .find(|candidate| candidate.id.as_uuid() == *id);
        match classify_reference(candidate, author) {
            Reference::Usable if candidate.is_some_and(|media| media.used_in_articles) => {}
            Reference::Usable | Reference::Publishable => to_publish.push(*id),
            Reference::NotReady => return Err(MediaReferenceError::NotReady(MediaId::from(*id))),
            Reference::NotReleased => {
                return Err(MediaReferenceError::NotReleased(MediaId::from(*id)));
            }
            Reference::Unavailable => unresolved.push(*id),
        }
    }
    if !unresolved.is_empty() {
        let inherited =
            repository::find_revision_references(connection, inherited_from, &unresolved).await?;
        if let Some(missing) = unresolved.iter().find(|id| !inherited.contains(id)) {
            return Err(MediaReferenceError::Unavailable(MediaId::from(*missing)));
        }
    }
    repository::publish_media(connection, &to_publish).await?;
    repository::insert_revision_references(connection, revision, ids).await?;
    Ok(())
}

pub(crate) async fn publish_replacing_media(
    connection: &mut PgConnection,
    owner: IdentityId,
    replaced: Option<MediaId>,
    media: Option<MediaId>,
) -> Result<(), MediaReferenceError> {
    let ids: Vec<Uuid> = [replaced, media]
        .into_iter()
        .flatten()
        .map(MediaId::as_uuid)
        .collect();
    let candidates = repository::lock_publication_candidates(connection, &ids).await?;
    let Some(media) = media else {
        return Ok(());
    };
    let candidate = candidates
        .iter()
        .find(|candidate| candidate.id == media && candidate.owner_id == owner);
    match classify_reference(candidate, owner) {
        Reference::Usable => Ok(()),
        Reference::Publishable => {
            Ok(repository::publish_media(connection, &[media.as_uuid()]).await?)
        }
        Reference::NotReady => Err(MediaReferenceError::NotReady(media)),
        Reference::NotReleased => Err(MediaReferenceError::NotReleased(media)),
        Reference::Unavailable => Err(MediaReferenceError::Unavailable(media)),
    }
}

pub(crate) async fn unpublish_unused_media(
    connection: &mut PgConnection,
    media: &[MediaId],
) -> Result<(), sqlx::Error> {
    repository::unpublish_unused_media(connection, media).await
}

pub(crate) async fn find_profile_document_media(
    connection: &mut PgConnection,
    profile: IdentityId,
) -> Result<Vec<MediaId>, sqlx::Error> {
    repository::find_profile_references(connection, profile).await
}

pub(crate) async fn lock_media(
    connection: &mut PgConnection,
    media: &[MediaId],
) -> Result<(), sqlx::Error> {
    let ids: Vec<Uuid> = media.iter().copied().map(MediaId::as_uuid).collect();
    repository::lock_publication_candidates(connection, &ids).await?;
    Ok(())
}

pub(crate) async fn publish_profile_document_media(
    connection: &mut PgConnection,
    profile: IdentityId,
    media: &[Uuid],
    keeps_published_media: bool,
) -> Result<(), MediaReferenceError> {
    let mut wanted: Vec<MediaId> = media.iter().copied().map(MediaId::from).collect();
    wanted.sort_unstable();
    wanted.dedup();
    let existing = repository::find_profile_references(connection, profile).await?;
    let (kept, dropped): (Vec<MediaId>, Vec<MediaId>) = existing
        .into_iter()
        .partition(|id| wanted.binary_search(id).is_ok());
    let added: Vec<MediaId> = wanted
        .iter()
        .filter(|id| !kept.contains(id))
        .copied()
        .collect();

    let ids: Vec<Uuid> = wanted
        .iter()
        .chain(&dropped)
        .copied()
        .map(MediaId::as_uuid)
        .collect();
    let candidates = repository::lock_publication_candidates(connection, &ids).await?;
    let mut to_publish = Vec::new();
    for id in &wanted {
        let candidate = candidates.iter().find(|candidate| candidate.id == *id);
        match classify_reference(candidate, profile) {
            Reference::Usable => {}
            Reference::Publishable => to_publish.push(id.as_uuid()),
            Reference::NotReady => return Err(MediaReferenceError::NotReady(*id)),
            Reference::NotReleased => return Err(MediaReferenceError::NotReleased(*id)),
            Reference::Unavailable if keeps_published_media && kept.contains(id) => {}
            Reference::Unavailable => return Err(MediaReferenceError::Unavailable(*id)),
        }
    }
    repository::delete_profile_references(connection, profile, &dropped).await?;
    repository::insert_profile_references(connection, profile, &added).await?;
    repository::publish_media(connection, &to_publish).await?;
    repository::unpublish_unused_media(connection, &dropped).await?;
    Ok(())
}

pub(crate) async fn release_dropped_profile_document_media(
    connection: &mut PgConnection,
    profile: IdentityId,
    remaining: &[Uuid],
) -> Result<(), sqlx::Error> {
    let dropped: Vec<MediaId> = repository::find_profile_references(connection, profile)
        .await?
        .into_iter()
        .filter(|id| !remaining.contains(&id.as_uuid()))
        .collect();
    if dropped.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = dropped.iter().copied().map(MediaId::as_uuid).collect();
    repository::lock_publication_candidates(connection, &ids).await?;
    repository::delete_profile_references(connection, profile, &dropped).await?;
    repository::unpublish_unused_media(connection, &dropped).await
}

enum Reference {
    Usable,
    Publishable,
    NotReady,
    NotReleased,
    Unavailable,
}

fn classify_reference(candidate: Option<&PublicationCandidate>, author: IdentityId) -> Reference {
    let Some(candidate) = candidate else {
        return Reference::Unavailable;
    };
    let status = MediaStatus::parse(&candidate.status);
    let owned = candidate.owner_id == author;
    let public = MediaVisibility::parse(&candidate.visibility) == Some(MediaVisibility::Public);
    match status {
        Some(MediaStatus::Ready) if public && (owned || candidate.used_in_articles) => {
            Reference::Usable
        }
        Some(MediaStatus::Ready) if owned => {
            let releasable = check_release_requirements(
                candidate.license.as_deref(),
                &candidate.creator,
                candidate.source_url.as_deref(),
            )
            .is_ok();
            if candidate.released && releasable {
                Reference::Publishable
            } else {
                Reference::NotReleased
            }
        }
        Some(MediaStatus::Uploading | MediaStatus::Pending | MediaStatus::Processing) if owned => {
            Reference::NotReady
        }
        _ => Reference::Unavailable,
    }
}

// SPDX-License-Identifier: AGPL-3.0-only

use std::{sync::Arc, time::Duration};

use sqlx::PgPool;
use uuid::Uuid;

use super::{
    BlobDeletions, MediaState, delete_retired_blobs, repository, retire_unreferenced_blobs,
    storage::StorageError,
};

const CLEANUP_BATCH_SIZE: i64 = 100;
const FAILED_MEDIA_RETENTION: Duration = Duration::from_secs(24 * 3600);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct MediaCleanup {
    pub abandoned_uploads: usize,
    pub failed_media: u64,
    pub orphaned_staging: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum MediaCleanupError {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

pub async fn run_media_cleanup(db: PgPool, media: Arc<MediaState>) {
    let mut ticks = tokio::time::interval(media.settings.cleanup_interval);
    loop {
        ticks.tick().await;
        match clean_up_media(&db, &media).await {
            Ok(cleanup) if cleanup != MediaCleanup::default() => {
                tracing::info!(
                    abandoned_uploads = cleanup.abandoned_uploads,
                    failed_media = cleanup.failed_media,
                    orphaned_staging = cleanup.orphaned_staging,
                    "media cleanup finished"
                );
            }
            Ok(_) => {}
            Err(error) => tracing::error!(%error, "media cleanup failed"),
        }
        match retire_unreferenced_blobs(&db).await {
            Ok(0) => {}
            Ok(blobs) => tracing::info!(blobs, "retired unreferenced media blobs"),
            Err(error) => tracing::error!(%error, "retiring media blobs failed"),
        }
        match delete_retired_blobs(&db, &media).await {
            Ok(deletions) => log_blob_deletions(&deletions),
            Err(error) => tracing::error!(%error, "deleting retired media blobs failed"),
        }
    }
}

fn log_blob_deletions(deletions: &BlobDeletions) {
    if *deletions == BlobDeletions::default() {
        return;
    }
    tracing::info!(
        deleted = deletions.deleted,
        freed_bytes = deletions.freed_bytes,
        failed = deletions.failed,
        "retired media blobs processed"
    );
    if let Some(stuck) = &deletions.stuck {
        tracing::warn!(
            blobs = stuck.blobs,
            bytes = stuck.bytes,
            oldest_age_seconds = stuck.oldest_age.as_secs(),
            failures = ?stuck.failures,
            "retired media blobs cannot be deleted from the media storage"
        );
    }
}

pub async fn clean_up_media(
    db: &PgPool,
    media: &MediaState,
) -> Result<MediaCleanup, MediaCleanupError> {
    let stale_age = media.settings.stale_upload_age();
    let mut cleanup = MediaCleanup::default();

    loop {
        let abandoned = repository::delete_stale_uploads(db, stale_age, CLEANUP_BATCH_SIZE).await?;
        for id in &abandoned {
            media.storage.delete_staging(*id).await?;
        }
        cleanup.abandoned_uploads += abandoned.len();
        if (abandoned.len() as i64) < CLEANUP_BATCH_SIZE {
            break;
        }
    }

    loop {
        let deleted =
            repository::delete_failed_media(db, FAILED_MEDIA_RETENTION, CLEANUP_BATCH_SIZE).await?;
        cleanup.failed_media += deleted;
        if deleted < CLEANUP_BATCH_SIZE as u64 {
            break;
        }
    }

    let staged: Vec<Uuid> = media
        .storage
        .list_staging()
        .await?
        .into_iter()
        .filter(|object| object.age > stale_age)
        .map(|object| object.media_id.as_uuid())
        .collect();
    for batch in staged.chunks(CLEANUP_BATCH_SIZE as usize) {
        let active = repository::find_staged_media(db, batch).await?;
        for id in batch {
            let id = (*id).into();
            if !active.contains(&id) {
                media.storage.delete_staging(id).await?;
                cleanup.orphaned_staging += 1;
            }
        }
    }
    Ok(cleanup)
}

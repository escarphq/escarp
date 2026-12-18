// SPDX-License-Identifier: AGPL-3.0-only

use std::{sync::Arc, time::Duration};

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{Checksum, MediaState, repository, storage::StorageError};

const CLEANUP_BATCH_SIZE: i64 = 100;
const FAILED_MEDIA_RETENTION: Duration = Duration::from_secs(24 * 3600);
const BLOB_GRACE_PERIOD: Duration = Duration::from_secs(24 * 3600);
const BLOB_BATCH_SIZE: i64 = 50;
const MAX_BLOB_BATCHES_PER_RUN: usize = 20;
const BLOB_DELETION_LIMITS: BlobDeletionLimits = BlobDeletionLimits {
    timeout: Duration::from_secs(60),
    settle: Duration::from_secs(10),
};

#[derive(Debug, Clone, Copy)]
struct BlobDeletionLimits {
    timeout: Duration,
    settle: Duration,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct MediaCleanup {
    pub abandoned_uploads: usize,
    pub failed_media: u64,
    pub orphaned_staging: usize,
    pub collected_blobs: usize,
    pub freed_bytes: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum MediaCleanupError {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("failed to delete an unreferenced media blob")]
    BlobDeletion(#[source] StorageError),
    #[error("deleting unreferenced media blobs timed out")]
    BlobDeletionTimedOut,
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
                    collected_blobs = cleanup.collected_blobs,
                    freed_bytes = cleanup.freed_bytes,
                    "media cleanup finished"
                );
            }
            Ok(_) => {}
            Err(error) => tracing::error!(%error, "media cleanup failed"),
        }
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

    for _ in 0..MAX_BLOB_BATCHES_PER_RUN {
        let (collected, locked) =
            collect_unreferenced_blobs(db, media, BLOB_DELETION_LIMITS).await?;
        cleanup.collected_blobs += collected.len();
        cleanup.freed_bytes += collected.iter().map(|(_, size)| size).sum::<u64>();
        if (locked as i64) < BLOB_BATCH_SIZE {
            break;
        }
    }
    Ok(cleanup)
}

async fn collect_unreferenced_blobs(
    db: &PgPool,
    media: &MediaState,
    limits: BlobDeletionLimits,
) -> Result<(Vec<(Checksum, u64)>, usize), MediaCleanupError> {
    let mut transaction = db.begin().await?;
    let candidates =
        repository::lock_collectable_blobs(&mut transaction, BLOB_GRACE_PERIOD, BLOB_BATCH_SIZE)
            .await?;
    let collected = repository::delete_unreferenced_blobs(&mut transaction, &candidates).await?;
    let deletion = tokio::time::timeout(
        limits.timeout,
        delete_blob_objects(&mut transaction, media, &collected),
    )
    .await
    .unwrap_or(Err(MediaCleanupError::BlobDeletionTimedOut));
    if let Err(error) = deletion {
        tokio::time::sleep(limits.settle).await;
        if let Err(rollback) = transaction.rollback().await {
            tracing::warn!(error = %rollback, "failed to roll back a blob collection");
        }
        return Err(error);
    }
    transaction.commit().await?;
    Ok((collected, candidates.len()))
}

async fn delete_blob_objects(
    connection: &mut PgConnection,
    media: &MediaState,
    blobs: &[(Checksum, u64)],
) -> Result<(), MediaCleanupError> {
    for (checksum, _) in blobs {
        repository::confirm_transaction_open(connection).await?;
        media
            .storage
            .delete_blob(*checksum)
            .await
            .map_err(MediaCleanupError::BlobDeletion)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use tokio::net::TcpListener;

    use super::*;
    use crate::{
        config::{MediaConfig, S3StorageConfig},
        media::MediaStorage,
    };

    async fn unresponsive_storage() -> MediaStorage {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let mut connections = Vec::new();
            while let Ok((stream, _)) = listener.accept().await {
                connections.push(stream);
            }
        });
        MediaStorage::s3(&S3StorageConfig {
            bucket: "escarp-media".to_owned(),
            region: "us-east-1".to_owned(),
            endpoint: Some(format!("http://{address}")),
            access_key_id: "escarp-test".to_owned(),
            secret_access_key: "escarp-test-secret".to_owned(),
            virtual_hosted_style: false,
        })
        .unwrap()
    }

    async fn insert_collectable_blob(db: &PgPool, checksum: Checksum) {
        sqlx::query(
            "INSERT INTO media_blobs (sha256, byte_size, written_at)
             VALUES ($1, 7, now() - interval '2 days')",
        )
        .bind(checksum.as_bytes().as_slice())
        .execute(db)
        .await
        .unwrap();
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn keeps_blob_locks_until_failed_deletions_settle(db: PgPool) {
        let directory = tempfile::TempDir::new().unwrap();
        let checksum = Checksum::of(b"failing");
        let hex = checksum.to_hex();
        let occupied = directory.path().join("blobs").join(&hex[..2]).join(&hex);
        std::fs::create_dir_all(&occupied).unwrap();
        std::fs::write(occupied.join("occupied"), b"x").unwrap();
        let storage = MediaStorage::local(directory.path()).unwrap();
        let media = MediaState::new(storage, &MediaConfig::default());
        insert_collectable_blob(&db, checksum).await;
        let limits = BlobDeletionLimits {
            timeout: Duration::from_secs(30),
            settle: Duration::from_millis(300),
        };

        let started = std::time::Instant::now();
        let result = collect_unreferenced_blobs(&db, &media, limits).await;

        assert!(matches!(result, Err(MediaCleanupError::BlobDeletion(_))));
        assert!(started.elapsed() >= limits.settle);
        let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM media_blobs")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(rows, 1);
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn releases_blob_locks_when_storage_hangs(db: PgPool) {
        let media = MediaState::new(unresponsive_storage().await, &MediaConfig::default());
        insert_collectable_blob(&db, Checksum::of(b"hanging")).await;
        let limits = BlobDeletionLimits {
            timeout: Duration::from_millis(200),
            settle: Duration::from_millis(50),
        };

        let started = std::time::Instant::now();
        let result = collect_unreferenced_blobs(&db, &media, limits).await;

        assert!(matches!(
            result,
            Err(MediaCleanupError::BlobDeletionTimedOut)
        ));
        assert!(started.elapsed() < Duration::from_secs(5));
        let mut transaction = db.begin().await.unwrap();
        let locked: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM (SELECT 1 FROM media_blobs FOR UPDATE NOWAIT) AS locked",
        )
        .fetch_one(&mut *transaction)
        .await
        .unwrap();
        assert_eq!(locked, 1);
    }
}

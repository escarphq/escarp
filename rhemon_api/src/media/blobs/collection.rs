// SPDX-License-Identifier: AGPL-3.0-only

use std::time::{Duration, Instant};

use futures_util::future::join_all;
use sqlx::PgPool;

use super::{
    BlobKey,
    repository::{self, DeletionStage, RetryBackoff},
};
use crate::media::{MediaState, storage::StorageError};

const GRACE_PERIOD: Duration = Duration::from_secs(24 * 3600);
const QUARANTINE: Duration = Duration::from_secs(24 * 3600);
const RETIREMENT_BATCH_SIZE: i64 = 50;
const MAX_RETIREMENT_BATCHES_PER_RUN: usize = 20;
const RETIREMENT_STATEMENT_TIMEOUT: Duration = Duration::from_secs(30);
const PARALLEL_DELETIONS: i64 = 4;
const MAX_CONSECUTIVE_FAILURES: usize = 5;
pub(super) const STUCK_AFTER_ATTEMPTS: i32 = 8;
const RETRY_BACKOFF: RetryBackoff = RetryBackoff {
    initial: Duration::from_secs(600),
    maximum: Duration::from_secs(24 * 3600),
};
const DELETION_LIMITS: DeletionLimits = DeletionLimits {
    attempt: Duration::from_secs(30),
    pass: Duration::from_secs(60),
};

#[derive(Debug, Clone, Copy)]
struct DeletionLimits {
    attempt: Duration,
    pass: Duration,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct BlobDeletions {
    pub deleted: usize,
    pub freed_bytes: u64,
    pub failed: usize,
    pub stuck: Option<StuckBlobDeletions>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct StuckBlobDeletions {
    pub blobs: i64,
    pub bytes: i64,
    pub oldest_age: Duration,
    pub failures: Vec<String>,
}

pub async fn retire_unreferenced_blobs(db: &PgPool) -> Result<u64, sqlx::Error> {
    let mut retired = 0;
    for _ in 0..MAX_RETIREMENT_BATCHES_PER_RUN {
        let mut transaction = db.begin().await?;
        repository::limit_statement_duration(&mut transaction, RETIREMENT_STATEMENT_TIMEOUT)
            .await?;
        let candidates = repository::lock_collectable_blobs(
            &mut transaction,
            GRACE_PERIOD,
            RETIREMENT_BATCH_SIZE,
        )
        .await?;
        if candidates.is_empty() {
            break;
        }
        retired += repository::retire_blobs(&mut transaction, &candidates, QUARANTINE).await?;
        transaction.commit().await?;
        if (candidates.len() as i64) < RETIREMENT_BATCH_SIZE {
            break;
        }
    }
    Ok(retired)
}

pub async fn delete_retired_blobs(
    db: &PgPool,
    media: &MediaState,
) -> Result<BlobDeletions, sqlx::Error> {
    delete_due_blobs(db, media, DELETION_LIMITS).await
}

async fn delete_due_blobs(
    db: &PgPool,
    media: &MediaState,
    limits: DeletionLimits,
) -> Result<BlobDeletions, sqlx::Error> {
    let mut deletions = BlobDeletions::default();
    let mut has_stuck_failures = false;
    for stage in [DeletionStage::FirstAttempt, DeletionStage::Retry] {
        has_stuck_failures |= run_deletion_pass(db, media, stage, limits, &mut deletions).await?;
    }
    if has_stuck_failures {
        let summary = repository::summarize_stuck_deletions(db, STUCK_AFTER_ATTEMPTS).await?;
        deletions.stuck = Some(StuckBlobDeletions {
            blobs: summary.blobs,
            bytes: summary.bytes,
            oldest_age: Duration::from_secs(
                u64::try_from(summary.oldest_age_seconds).unwrap_or_default(),
            ),
            failures: summary.failures,
        });
    }
    Ok(deletions)
}

async fn run_deletion_pass(
    db: &PgPool,
    media: &MediaState,
    stage: DeletionStage,
    limits: DeletionLimits,
    deletions: &mut BlobDeletions,
) -> Result<bool, sqlx::Error> {
    let started = Instant::now();
    let mut consecutive_failures = 0;
    let mut has_stuck_failures = false;
    while consecutive_failures < MAX_CONSECUTIVE_FAILURES && started.elapsed() < limits.pass {
        let claims =
            repository::claim_deletions(db, stage, RETRY_BACKOFF, PARALLEL_DELETIONS).await?;
        if claims.is_empty() {
            break;
        }
        let attempts = claims
            .iter()
            .map(|claim| attempt_deletion(media, claim.key, limits.attempt));
        let results = join_all(attempts).await;
        for (claim, result) in claims.iter().zip(results) {
            match result {
                Ok(()) => {
                    consecutive_failures = 0;
                    if repository::complete_deletion(db, claim.key).await? {
                        deletions.deleted += 1;
                        deletions.freed_bytes += claim.byte_size;
                    }
                }
                Err(failure) => {
                    consecutive_failures += 1;
                    deletions.failed += 1;
                    has_stuck_failures |= claim.attempts >= STUCK_AFTER_ATTEMPTS;
                    repository::record_deletion_failure(db, claim.key, failure).await?;
                }
            }
        }
    }
    Ok(has_stuck_failures)
}

async fn attempt_deletion(
    media: &MediaState,
    key: BlobKey,
    timeout: Duration,
) -> Result<(), &'static str> {
    match tokio::time::timeout(timeout, media.storage.delete_blob(key)).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(StorageError::Store(
            object_store::Error::PermissionDenied { .. }
            | object_store::Error::Unauthenticated { .. },
        ))) => Err("permission_denied"),
        Ok(Err(_)) => Err("storage_error"),
        Err(_) => Err("timed_out"),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use tokio::net::TcpListener;
    use uuid::Uuid;

    use super::*;
    use crate::{
        config::{MediaConfig, S3StorageConfig},
        media::{Checksum, MediaStorage},
    };

    const LIMITS: DeletionLimits = DeletionLimits {
        attempt: Duration::from_millis(200),
        pass: Duration::from_millis(300),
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
            bucket: "rhemon-media".to_owned(),
            region: "us-east-1".to_owned(),
            endpoint: Some(format!("http://{address}")),
            access_key_id: "rhemon-test".to_owned(),
            secret_access_key: "rhemon-test-secret".to_owned(),
            virtual_hosted_style: false,
        })
        .unwrap()
    }

    async fn queue_deletions(db: &PgPool, count: u8) {
        for index in 0..count {
            sqlx::query(
                "INSERT INTO media_blob_deletions (sha256, generation, byte_size, next_attempt_at)
                 VALUES ($1, $2, 7, now())",
            )
            .bind(Checksum::of(&[index]).as_bytes().as_slice())
            .bind(Uuid::now_v7())
            .execute(db)
            .await
            .unwrap();
        }
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn limits_the_time_spent_on_a_hanging_storage(db: PgPool) {
        let media = MediaState::new(unresponsive_storage().await, &MediaConfig::default());
        queue_deletions(&db, 20).await;

        let started = Instant::now();
        let deletions = delete_due_blobs(&db, &media, LIMITS).await.unwrap();

        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(deletions.deleted, 0);
        assert!((4..=8).contains(&deletions.failed), "{deletions:?}");
        let timed_out: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM media_blob_deletions
             WHERE last_failure = 'timed_out' AND attempts = 1
               AND next_attempt_at > now() + interval '9 minutes'",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(usize::try_from(timed_out).unwrap(), deletions.failed);
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn doubles_the_retry_delay_up_to_one_day(db: PgPool) {
        queue_deletions(&db, 1).await;
        let mut delays = Vec::new();
        for attempt in 1..=12 {
            let stage = if attempt == 1 {
                DeletionStage::FirstAttempt
            } else {
                DeletionStage::Retry
            };
            let claims = repository::claim_deletions(&db, stage, RETRY_BACKOFF, 1)
                .await
                .unwrap();
            assert_eq!(claims.len(), 1);
            assert_eq!(claims[0].attempts, attempt);
            let minutes: i64 = sqlx::query_scalar(
                "SELECT round(extract(epoch FROM next_attempt_at - now()) / 60)::INT8
                 FROM media_blob_deletions",
            )
            .fetch_one(&db)
            .await
            .unwrap();
            delays.push(minutes);
            sqlx::query("UPDATE media_blob_deletions SET next_attempt_at = now()")
                .execute(&db)
                .await
                .unwrap();
        }

        assert_eq!(
            delays,
            [10, 20, 40, 80, 160, 320, 640, 1280, 1440, 1440, 1440, 1440]
        );
    }
}

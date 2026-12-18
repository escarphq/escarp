// SPDX-License-Identifier: AGPL-3.0-only

use std::{sync::Arc, time::Duration};

use futures_util::future::join_all;
use sqlx::PgPool;

use super::{
    Checksum, ImageFormat, MediaState,
    processing::{ProcessedImage, process_image},
    repository::{self, ClaimedMedia},
    storage::StorageError,
};

const PROCESSING_LEASE: Duration = Duration::from_secs(300);
const MAX_PROCESSING_ATTEMPTS: i32 = 5;
const RETRY_DELAY: Duration = Duration::from_secs(30);
const IDLE_POLL_INTERVAL: Duration = Duration::from_secs(30);
const ERROR_BACKOFF: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
#[error("media processing failed: {0}")]
pub struct ProcessingError(#[from] sqlx::Error);

enum Outcome {
    Completed(ProcessedImage),
    Failed(&'static str),
    Retry,
}

pub async fn run_media_processing(db: PgPool, media: Arc<MediaState>) {
    let workers =
        (0..media.settings.processing_concurrency).map(|_| process_continuously(&db, &media));
    join_all(workers).await;
}

async fn process_continuously(db: &PgPool, media: &MediaState) {
    loop {
        match process_next_media(db, media).await {
            Ok(true) => {}
            Ok(false) => media.wait_for_processing(IDLE_POLL_INTERVAL).await,
            Err(error) => {
                tracing::error!(%error, "media processing failed");
                tokio::time::sleep(ERROR_BACKOFF).await;
            }
        }
    }
}

pub async fn process_next_media(db: &PgPool, media: &MediaState) -> Result<bool, ProcessingError> {
    let Some(claim) = repository::claim_next_media(db, PROCESSING_LEASE).await? else {
        return Ok(false);
    };
    let outcome = if claim.attempts > MAX_PROCESSING_ATTEMPTS {
        Outcome::Failed("processing_failed")
    } else {
        process_claim(db, media, &claim).await
    };
    match outcome {
        Outcome::Completed(processed) => {
            let completed = repository::complete_processing(
                db,
                &claim,
                processed.width,
                processed.height,
                &processed.variants,
            )
            .await?;
            if completed {
                delete_staging(media, &claim).await;
            }
        }
        Outcome::Failed(failure) => {
            tracing::info!(media_id = %claim.id, failure, "media upload rejected");
            if repository::fail_processing(db, &claim, failure).await? {
                delete_staging(media, &claim).await;
            }
        }
        Outcome::Retry => {
            let delay = RETRY_DELAY * u32::try_from(claim.attempts).unwrap_or(1);
            repository::reschedule_processing(db, &claim, delay).await?;
        }
    }
    Ok(true)
}

async fn process_claim(db: &PgPool, media: &MediaState, claim: &ClaimedMedia) -> Outcome {
    let (Some(format), Some(expected), Ok(byte_size)) = (
        ImageFormat::from_content_type(&claim.content_type),
        Checksum::from_slice(&claim.sha256),
        u64::try_from(claim.byte_size),
    ) else {
        return Outcome::Failed("processing_failed");
    };
    let data = match media.storage.read_staging(claim.id, byte_size).await {
        Ok(data) => data,
        Err(StorageError::NotFound | StorageError::TooLarge) => {
            return Outcome::Failed("processing_failed");
        }
        Err(error) => {
            tracing::warn!(%error, media_id = %claim.id, "failed to read a staged upload");
            return Outcome::Retry;
        }
    };
    if Checksum::of(&data) != expected {
        return Outcome::Failed("processing_failed");
    }

    let limits = media.settings.image_limits;
    let source = data.clone();
    let processed =
        match tokio::task::spawn_blocking(move || process_image(&source, format, limits)).await {
            Ok(Ok(processed)) => processed,
            Ok(Err(rejection)) => return Outcome::Failed(rejection.code()),
            Err(error) => {
                tracing::error!(%error, media_id = %claim.id, "image processing panicked");
                return Outcome::Failed("processing_failed");
            }
        };

    let mut blobs = vec![(expected, data)];
    blobs.extend(
        processed
            .variants
            .iter()
            .map(|variant| (variant.checksum, variant.data.clone())),
    );
    let registered: Vec<(Checksum, u64)> = blobs
        .iter()
        .map(|(checksum, data)| (*checksum, data.len() as u64))
        .collect();
    if let Err(error) = repository::register_blobs(db, &registered).await {
        tracing::warn!(%error, media_id = %claim.id, "failed to register media blobs");
        return Outcome::Retry;
    }
    for (checksum, data) in blobs {
        if let Err(error) = media.storage.put_blob(checksum, data).await {
            tracing::warn!(%error, media_id = %claim.id, "failed to store media");
            return Outcome::Retry;
        }
    }
    Outcome::Completed(processed)
}

async fn delete_staging(media: &MediaState, claim: &ClaimedMedia) {
    if let Err(error) = media.storage.delete_staging(claim.id).await {
        tracing::warn!(%error, media_id = %claim.id, "failed to delete a staged upload");
    }
}

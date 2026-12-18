// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use tokio::sync::{Notify, Semaphore, SemaphorePermit};

use super::{MediaStorage, processing::ImageLimits};
use crate::config::MediaConfig;

const STALE_UPLOAD_FACTOR: u32 = 2;

pub(super) struct MediaSettings {
    pub(super) max_upload_bytes: u64,
    pub(super) quota_bytes: u64,
    pub(super) quota_items: u32,
    pub(super) account_upload_concurrency: u32,
    pub(super) upload_timeout: Duration,
    pub(super) processing_concurrency: usize,
    pub(super) cleanup_interval: Duration,
    pub(super) image_limits: ImageLimits,
}

impl MediaSettings {
    pub(super) fn stale_upload_age(&self) -> Duration {
        self.upload_timeout * STALE_UPLOAD_FACTOR
    }
}

pub struct MediaState {
    pub(super) storage: MediaStorage,
    pub(super) settings: MediaSettings,
    upload_permits: Semaphore,
    processing_wakeup: Notify,
}

#[derive(Debug, thiserror::Error)]
#[error("too many uploads are in progress")]
pub(super) struct UploadsBusy;

impl MediaState {
    pub fn new(storage: MediaStorage, config: &MediaConfig) -> Self {
        Self {
            storage,
            settings: MediaSettings {
                max_upload_bytes: config.max_upload_bytes,
                quota_bytes: config.quota_bytes,
                quota_items: config.quota_items,
                account_upload_concurrency: config.account_upload_concurrency,
                upload_timeout: config.upload_timeout,
                processing_concurrency: config.processing_concurrency.get(),
                cleanup_interval: config.cleanup_interval,
                image_limits: ImageLimits {
                    max_pixels: config.max_pixels,
                    max_dimension: config.max_dimension,
                },
            },
            upload_permits: Semaphore::new(config.upload_concurrency.get()),
            processing_wakeup: Notify::new(),
        }
    }

    pub(super) fn begin_upload(&self) -> Result<SemaphorePermit<'_>, UploadsBusy> {
        self.upload_permits.try_acquire().map_err(|_| UploadsBusy)
    }

    pub(super) fn wake_processing(&self) {
        self.processing_wakeup.notify_one();
    }

    pub(super) async fn wait_for_processing(&self, timeout: Duration) {
        let _ = tokio::time::timeout(timeout, self.processing_wakeup.notified()).await;
    }
}

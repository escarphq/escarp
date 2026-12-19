// SPDX-License-Identifier: AGPL-3.0-only

use tokio::sync::{Semaphore, SemaphorePermit};

use crate::{
    accounts::IdentityId,
    config::DraftConfig,
    rate_limit::{RateLimited, RateLimiter},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftLimits {
    pub draft_limit: u32,
    pub quota_bytes: u64,
}

impl From<&DraftConfig> for DraftLimits {
    fn from(config: &DraftConfig) -> Self {
        Self {
            draft_limit: config.draft_limit,
            quota_bytes: config.quota_bytes,
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("too many drafts are being processed")]
pub(crate) struct DraftDocumentsBusy;

pub struct DraftState {
    pub(crate) limits: DraftLimits,
    document_permits: Semaphore,
    write_limiter: RateLimiter<IdentityId>,
}

impl DraftState {
    pub fn new(config: &DraftConfig) -> Self {
        Self {
            limits: DraftLimits::from(config),
            document_permits: Semaphore::new(config.document_concurrency.get()),
            write_limiter: RateLimiter::new(config.save_limit, config.save_limit_window),
        }
    }

    pub(crate) fn record_write(&self, owner: IdentityId) -> Result<(), RateLimited> {
        self.write_limiter.record_key(owner)
    }

    pub(crate) fn begin_document_work(&self) -> Result<SemaphorePermit<'_>, DraftDocumentsBusy> {
        self.document_permits
            .try_acquire()
            .map_err(|_| DraftDocumentsBusy)
    }
}

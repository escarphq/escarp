// SPDX-License-Identifier: AGPL-3.0-only

use std::{num::NonZeroU64, sync::Arc, time::Duration};

use tokio::sync::{OwnedSemaphorePermit, Semaphore, SemaphorePermit};

use crate::{config::DocumentReadConfig, error::ApiError};

const MEMORY_PER_STORED_BYTE: u64 = 84;
const MEMORY_UNIT_BYTES: u64 = 64 * 1024;
const SMALL_READS_SHARE: u32 = 4;
const SMALL_READS_PER_POOL: u32 = 8;
const PARALLEL_ANALYSES: usize = 1;
const PARALLEL_COMPARISONS: usize = 4;
const READ_WAIT_LIMIT: Duration = Duration::from_secs(10);
const READS_RETRY_AFTER: Duration = Duration::from_secs(5);

pub struct DocumentReads {
    small: ReadPool,
    large: ReadPool,
    analysis: Arc<Semaphore>,
    comparisons: Arc<Semaphore>,
}

struct ReadPool {
    permits: Arc<Semaphore>,
    units: u32,
}

#[must_use]
pub struct DocumentReadPermit<'a> {
    _permit: SemaphorePermit<'a>,
}

#[must_use]
pub struct OwnedDocumentReadPermit {
    _permit: OwnedSemaphorePermit,
}

#[derive(Debug, thiserror::Error)]
#[error("document reads are busy")]
pub struct DocumentReadsBusy;

impl DocumentReads {
    pub fn new(memory_bytes: NonZeroU64) -> Self {
        let units = u32::try_from(memory_bytes.get() / MEMORY_UNIT_BYTES)
            .unwrap_or(u32::MAX)
            .max(2);
        let small_units = (units / SMALL_READS_SHARE).max(1);
        Self {
            small: ReadPool::new(small_units),
            large: ReadPool::new(units - small_units),
            analysis: Arc::new(Semaphore::new(PARALLEL_ANALYSES)),
            comparisons: Arc::new(Semaphore::new(PARALLEL_COMPARISONS)),
        }
    }

    pub async fn begin_analysis(&self) -> Result<OwnedSemaphorePermit, DocumentReadsBusy> {
        acquire_slot(&self.analysis).await
    }

    pub async fn begin_comparison(&self) -> Result<OwnedSemaphorePermit, DocumentReadsBusy> {
        acquire_slot(&self.comparisons).await
    }

    pub async fn reserve(
        &self,
        stored_bytes: u64,
    ) -> Result<DocumentReadPermit<'_>, DocumentReadsBusy> {
        let (pool, units) = self.select_pool(stored_bytes);
        let permit = tokio::time::timeout(READ_WAIT_LIMIT, pool.permits.acquire_many(units))
            .await
            .map_err(|_| DocumentReadsBusy)?
            .map_err(|_| DocumentReadsBusy)?;
        Ok(DocumentReadPermit { _permit: permit })
    }

    pub async fn reserve_owned(
        &self,
        stored_bytes: u64,
    ) -> Result<OwnedDocumentReadPermit, DocumentReadsBusy> {
        let (pool, units) = self.select_pool(stored_bytes);
        let permit = Arc::clone(&pool.permits).acquire_many_owned(units);
        let permit = tokio::time::timeout(READ_WAIT_LIMIT, permit)
            .await
            .map_err(|_| DocumentReadsBusy)?
            .map_err(|_| DocumentReadsBusy)?;
        Ok(OwnedDocumentReadPermit { _permit: permit })
    }

    fn select_pool(&self, stored_bytes: u64) -> (&ReadPool, u32) {
        let cost = stored_bytes
            .saturating_mul(MEMORY_PER_STORED_BYTE)
            .div_ceil(MEMORY_UNIT_BYTES)
            .max(1);
        let pool = if cost <= u64::from(self.small.units / SMALL_READS_PER_POOL) {
            &self.small
        } else {
            &self.large
        };
        let units = u32::try_from(cost).unwrap_or(u32::MAX).min(pool.units);
        (pool, units)
    }
}

async fn acquire_slot(slots: &Arc<Semaphore>) -> Result<OwnedSemaphorePermit, DocumentReadsBusy> {
    tokio::time::timeout(READ_WAIT_LIMIT, Arc::clone(slots).acquire_owned())
        .await
        .map_err(|_| DocumentReadsBusy)?
        .map_err(|_| DocumentReadsBusy)
}

impl Default for DocumentReads {
    fn default() -> Self {
        Self::new(DocumentReadConfig::default().memory_bytes)
    }
}

impl ReadPool {
    fn new(units: u32) -> Self {
        Self {
            permits: Arc::new(Semaphore::new(units as usize)),
            units,
        }
    }
}

impl From<DocumentReadsBusy> for ApiError {
    fn from(_: DocumentReadsBusy) -> Self {
        Self::ServiceBusy {
            retry_after: READS_RETRY_AFTER,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::task::{Context, Waker};

    use super::*;

    const MEMORY: NonZeroU64 = NonZeroU64::new(64 * MEMORY_UNIT_BYTES).unwrap();
    const LARGE_DOCUMENT: u64 = 8 * 1024 * 1024;
    const SMALL_DOCUMENT: u64 = MEMORY_UNIT_BYTES / MEMORY_PER_STORED_BYTE;
    const NO_WAIT: Duration = Duration::from_millis(50);

    async fn reserve_now(reads: &DocumentReads, bytes: u64) -> Option<DocumentReadPermit<'_>> {
        tokio::time::timeout(NO_WAIT, reads.reserve(bytes))
            .await
            .ok()
            .map(Result::unwrap)
    }

    #[tokio::test]
    async fn reads_a_document_larger_than_the_budget_alone() {
        let reads = DocumentReads::new(MEMORY);

        let large = reserve_now(&reads, LARGE_DOCUMENT).await;

        assert!(large.is_some());
        assert!(reserve_now(&reads, LARGE_DOCUMENT).await.is_none());
        drop(large);
        assert!(reserve_now(&reads, LARGE_DOCUMENT).await.is_some());
    }

    #[tokio::test]
    async fn small_reads_never_wait_for_large_ones() {
        let reads = DocumentReads::new(MEMORY);
        let _large = reserve_now(&reads, LARGE_DOCUMENT).await.unwrap();
        let mut waiting = std::pin::pin!(reads.reserve(LARGE_DOCUMENT));
        let mut context = Context::from_waker(Waker::noop());
        assert!(waiting.as_mut().poll(&mut context).is_pending());

        let small = reserve_now(&reads, SMALL_DOCUMENT).await;

        assert!(small.is_some());
    }

    #[tokio::test]
    async fn bounds_the_memory_of_small_reads() {
        let reads = DocumentReads::new(MEMORY);
        let mut admitted = Vec::new();
        while let Some(permit) = reserve_now(&reads, SMALL_DOCUMENT).await {
            admitted.push(permit);
        }

        assert_eq!(admitted.len(), (64 / SMALL_READS_SHARE) as usize);
    }
}

// SPDX-License-Identifier: AGPL-3.0-only

mod collection;
mod repository;

use std::fmt;

use uuid::Uuid;

use super::Checksum;

pub use collection::{
    BlobDeletions, StuckBlobDeletions, delete_retired_blobs, retire_unreferenced_blobs,
};
pub(crate) use repository::media_deletion_backlog;
pub(super) use repository::{lock_current_blobs, register_blobs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub(super) struct BlobGeneration(Uuid);

impl BlobGeneration {
    pub(super) const LEGACY: Self = Self(Uuid::nil());

    fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

impl fmt::Display for BlobGeneration {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0.hyphenated(), formatter)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BlobKey {
    pub(super) checksum: Checksum,
    pub(super) generation: BlobGeneration,
}

#[cfg(test)]
impl BlobKey {
    pub(super) fn legacy(checksum: Checksum) -> Self {
        Self {
            checksum,
            generation: BlobGeneration::LEGACY,
        }
    }

    pub(super) fn with_generation(checksum: Checksum, generation: Uuid) -> Self {
        Self {
            checksum,
            generation: BlobGeneration(generation),
        }
    }
}

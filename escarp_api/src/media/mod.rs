// SPDX-License-Identifier: AGPL-3.0-only

mod cleanup;
mod handlers;
mod models;
mod processing;
mod repository;
mod service;
mod state;
mod storage;
mod validation;
mod worker;

pub use cleanup::{MediaCleanup, MediaCleanupError, clean_up_media, run_media_cleanup};
pub(crate) use handlers::routes;
pub use models::{
    Attribution, Checksum, ImageFormat, Media, MediaId, MediaStatus, MediaVariant, MediaVisibility,
    RemovalReason, VariantFormat, VariantName,
};
pub(crate) use service::attach_revision_media;
pub use service::{
    FindMediaError, MediaReferenceError, QuotaUsage, RemoveMediaError, UpdateAttributionError,
    UploadMediaError, VariantLocation, find_media, find_variant, remove_media,
    update_media_attribution, upload_media,
};
pub use state::MediaState;
pub use storage::{MediaStorage, StorageError, StorageSetupError};
pub use validation::{AttributionChanges, AttributionError, AttributionUpdate};
pub use worker::{ProcessingError, process_next_media, run_media_processing};

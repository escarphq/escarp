// SPDX-License-Identifier: AGPL-3.0-only

mod blobs;
mod cleanup;
mod errors;
mod export;
mod handlers;
mod library;
mod licenses;
mod models;
mod moderation;
mod processing;
mod repository;
mod service;
mod state;
mod storage;
mod validation;
mod worker;

pub(crate) use blobs::media_deletion_backlog;
pub use blobs::{
    BlobDeletions, StuckBlobDeletions, delete_retired_blobs, retire_unreferenced_blobs,
};
pub use cleanup::{MediaCleanup, MediaCleanupError, clean_up_media, run_media_cleanup};
pub(crate) use errors::{
    reject_media_reference, reject_unavailable_media, reject_unready_media, reject_unreleased_media,
};
pub(crate) use export::list_exported_media;
pub(crate) use handlers::{VariantView, routes, variant_views};
pub use library::{
    DeleteMediaError, MAX_RESOLVED_MEDIA, MediaIdList, MediaIdListError, MediaResolution,
    MediaSearch, MediaSearchError, OwnMediaFilter, OwnMediaPage, PublicMediaCursor,
    PublicMediaCursorError, PublicMediaPage, ResolvedMedia, delete_media, list_own_media,
    list_public_media, resolve_media,
};
pub use licenses::MediaLicense;
pub use models::{
    Attribution, Checksum, ImageFormat, Media, MediaId, MediaStatus, MediaVariant, MediaVisibility,
    RemovalReason, VariantFormat, VariantName,
};
pub(crate) use repository::media_processing_backlog;
pub use service::{
    FindMediaError, MediaReferenceError, QuotaUsage, ReleaseMediaError, RemoveMediaError,
    UpdateAttributionError, UploadMediaError, VariantLocation, find_media, find_variant,
    release_media, remove_media, update_media_attribution, upload_media, withdraw_media_release,
};
pub(crate) use service::{
    RestoredMediaError, RetainedMedia, attach_restored_revision_media,
    attach_reverted_revision_media, attach_revision_media, find_profile_document_media,
    find_visible_media, lock_media, publish_profile_document_media, publish_replacing_media,
    referenced_media, release_dropped_profile_document_media, remove_media_in_transaction,
    replace_draft_media, replay_media_removal, unpublish_unused_media,
};
pub use state::MediaState;
pub use storage::{MediaStorage, StorageError, StorageSetupError};
pub use validation::{
    AttributionChanges, AttributionError, AttributionUpdate, ReleaseRequirementError,
};
pub use worker::{ProcessingError, process_next_media, run_media_processing};

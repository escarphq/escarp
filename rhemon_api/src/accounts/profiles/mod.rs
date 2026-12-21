// SPDX-License-Identifier: AGPL-3.0-only

mod biography;
mod default_avatar;
mod display_name;
mod documents;
mod export;
mod handlers;
mod models;
pub(super) mod repository;
mod service;
mod text;

pub use biography::{Biography, BiographyError};
pub(super) use default_avatar::DefaultAvatarColor;
pub use display_name::{DisplayName, DisplayNameError};
pub use documents::{
    ChangeProfileDocumentError, FindProfileDocumentError, ProfileDocument,
    ProfileDocumentVisibility, ProfileRevisionId, PublishProfileDocumentError,
    StoredProfileDocumentError, delete_profile_document, read_own_profile_document,
    read_public_profile_document, set_profile_document_visibility,
};
pub(crate) use documents::{
    find_current_profile_document_bytes, find_current_profile_document_value,
    find_exported_profile_document, find_own_profile_document, find_profile_document_language,
    publish_profile_document_in_transaction, respond_with_own_document,
};
pub(crate) use export::find_exported_profile;
pub(crate) use handlers::routes;
pub use models::PublicProfile;
pub use repository::find_public_profile_by_username;
pub(crate) use text::{is_blank_character, is_spoofing_character};

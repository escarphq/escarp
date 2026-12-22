// SPDX-License-Identifier: AGPL-3.0-only

mod errors;
mod export;
mod models;
mod repository;
mod service;

pub(crate) use export::{
    list_exported_article_consents, list_exported_bot_article_consents,
    list_exported_bot_profile_consents, list_exported_profile_consents,
};
pub use models::{
    CURRENT_LICENCE_KEY, CURRENT_TERMS_VERSION, ConsentReason, ConsentStatus, LicenceReference,
};
pub use service::{
    LicenceConsentError, LicenceConsentRequired, article_consent_status, profile_consent_status,
};
pub(crate) use service::{has_current_consent, require_article_consent, require_profile_consent};

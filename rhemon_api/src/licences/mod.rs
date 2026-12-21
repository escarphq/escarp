// SPDX-License-Identifier: AGPL-3.0-only

mod errors;
mod models;
mod repository;
mod service;

pub use models::{
    CURRENT_LICENCE_KEY, CURRENT_TERMS_VERSION, ConsentReason, ConsentStatus, LicenceReference,
};
pub use service::{
    LicenceConsentError, LicenceConsentRequired, article_consent_status, profile_consent_status,
};
pub(crate) use service::{require_article_consent, require_profile_consent};

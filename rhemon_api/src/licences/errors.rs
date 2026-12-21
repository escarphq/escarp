// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;

use super::{LicenceConsentError, LicenceConsentRequired, LicenceReference};
use crate::error::{ApiError, ErrorDetails};

impl From<LicenceConsentRequired> for ApiError {
    fn from(error: LicenceConsentRequired) -> Self {
        let mut details = ErrorDetails::new();
        details.insert("licence".to_owned(), json!(LicenceReference::current()));
        details.insert("reason".to_owned(), json!(error.reason));
        Self::conflict_with_details("licence_consent_required", error.to_string(), details)
    }
}

impl From<LicenceConsentError> for ApiError {
    fn from(error: LicenceConsentError) -> Self {
        match error {
            LicenceConsentError::Required(required) => required.into(),
            LicenceConsentError::Database(error) => Self::internal(error),
        }
    }
}

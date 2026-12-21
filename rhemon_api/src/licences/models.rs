// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Deserialize, Serialize};

pub const CURRENT_LICENCE_KEY: &str = "CC-BY-SA-4.0";
pub const CURRENT_TERMS_VERSION: &str = "1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LicenceReference {
    pub key: String,
    pub terms_version: String,
}

impl LicenceReference {
    pub fn current() -> Self {
        Self {
            key: CURRENT_LICENCE_KEY.to_owned(),
            terms_version: CURRENT_TERMS_VERSION.to_owned(),
        }
    }

    pub fn is_current(&self) -> bool {
        self.key == CURRENT_LICENCE_KEY && self.terms_version == CURRENT_TERMS_VERSION
    }

    pub fn from_stored(key: Option<String>, terms_version: Option<String>) -> Option<Self> {
        key.zip(terms_version)
            .map(|(key, terms_version)| Self { key, terms_version })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsentReason {
    Missing,
    TermsChanged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConsentStatus {
    pub required: bool,
    pub licence: LicenceReference,
    pub reason: Option<ConsentReason>,
}

impl ConsentStatus {
    pub fn required(reason: ConsentReason) -> Self {
        Self {
            required: true,
            licence: LicenceReference::current(),
            reason: Some(reason),
        }
    }

    pub fn missing() -> Self {
        Self::required(ConsentReason::Missing)
    }

    pub fn satisfied() -> Self {
        Self {
            required: false,
            licence: LicenceReference::current(),
            reason: None,
        }
    }
}

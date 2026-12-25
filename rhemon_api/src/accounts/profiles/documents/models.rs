// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::Document;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    articles::RedactionGeneration, content_language::ContentLanguage, licences::LicenceReference,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct ProfileRevisionId(Uuid);

impl ProfileRevisionId {
    pub(super) fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl From<Uuid> for ProfileRevisionId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ProfileDocumentVisibility {
    Public,
    Private,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileDocument {
    pub revision_id: ProfileRevisionId,
    pub published_at: String,
    pub language: ContentLanguage,
    pub visibility: ProfileDocumentVisibility,
    pub licence: Option<LicenceReference>,
    pub redaction_generation: Option<RedactionGeneration>,
    pub document: Document,
}

impl ProfileDocument {
    pub(super) fn with_redaction_generation(self, generation: RedactionGeneration) -> Self {
        Self {
            redaction_generation: Some(generation),
            ..self
        }
    }
}

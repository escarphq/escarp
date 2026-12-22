// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::{
    accounts::Username,
    redactions::{
        errors::RedactionError,
        models::{
            Category, ElementDigest, ElementSelection, OpenCopies, RawRequest, check_digest,
            invalid, parse_case_reference, parse_elements,
        },
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::redactions) struct ProfileTargets {
    pub(super) biography: bool,
    pub(super) display_name: bool,
    pub(super) elements: Option<ElementSelection>,
    pub(super) withdraw_document: bool,
}

impl ProfileTargets {
    pub(super) fn removes_everything(&self) -> bool {
        self.elements == Some(ElementSelection::Everything)
    }

    pub(super) fn to_value(&self) -> Value {
        let mut value = Map::new();
        if self.biography {
            value.insert("biography".to_owned(), json!(true));
        }
        if self.display_name {
            value.insert("display_name".to_owned(), json!(true));
        }
        if let Some(elements) = &self.elements {
            value.insert(
                "elements".to_owned(),
                match elements {
                    ElementSelection::Everything => json!("all"),
                    ElementSelection::Listed(ids) => json!(ids.iter().collect::<Vec<_>>()),
                },
            );
        }
        if self.withdraw_document {
            value.insert("withdraw_document".to_owned(), json!(true));
        }
        Value::Object(value)
    }
}

impl ProfileTargets {
    pub(super) fn from_value(value: Value) -> Result<Self, RedactionError> {
        let raw: RawProfileTargets =
            serde_json::from_value(value).map_err(|_| invalid("the targets are malformed"))?;
        Ok(Self {
            biography: raw.biography,
            display_name: raw.display_name,
            elements: raw.elements.as_ref().map(parse_elements).transpose()?,
            withdraw_document: raw.withdraw_document,
        })
    }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawProfileTargets {
    #[serde(default)]
    biography: bool,
    #[serde(default)]
    display_name: bool,
    elements: Option<Value>,
    #[serde(default)]
    withdraw_document: bool,
}

#[derive(Debug, Clone)]
pub(in crate::redactions) struct ProfileRedactionRequest {
    pub(super) id: Uuid,
    pub(super) category: Category,
    pub(super) case_reference: String,
    pub(super) dry_run: bool,
    pub(super) confirmed: bool,
    pub(super) dry_run_digest: Option<String>,
    pub(super) username: Username,
    pub(super) targets: ProfileTargets,
}

impl ProfileRedactionRequest {
    pub(in crate::redactions) fn is_dry_run(&self) -> bool {
        self.dry_run
    }
}

impl TryFrom<RawRequest> for ProfileRedactionRequest {
    type Error = RedactionError;

    fn try_from(raw: RawRequest) -> Result<Self, Self::Error> {
        let category = Category::parse(&raw.category).ok_or_else(|| invalid("unknown category"))?;
        let case_reference = parse_case_reference(&raw.case_reference)?;
        let username = raw
            .subject
            .username
            .as_deref()
            .ok_or_else(|| invalid("the subject needs a username"))
            .and_then(|name| {
                Username::parse(name).map_err(|_| invalid("the username is malformed"))
            })?;
        let targets = ProfileTargets::from_value(raw.targets)?;
        if !targets.biography
            && !targets.display_name
            && targets.elements.is_none()
            && !targets.withdraw_document
        {
            return Err(invalid("the request names no targets"));
        }
        if let Some(digest) = &raw.dry_run_digest
            && !check_digest(digest)
        {
            return Err(invalid("the dry run digest is malformed"));
        }
        Ok(Self {
            id: raw.id,
            category,
            case_reference,
            dry_run: raw.dry_run,
            confirmed: raw.confirm_irreversible,
            dry_run_digest: raw.dry_run_digest.map(|digest| digest.to_ascii_lowercase()),
            username,
            targets,
        })
    }
}

#[derive(Serialize)]
pub(in crate::redactions) struct ProfileAffected {
    pub(super) document_redacted: bool,
    pub(super) document_withdrawn: bool,
    pub(super) biography_reset: bool,
    pub(super) display_name_reset: bool,
    pub(super) drafts: usize,
}

#[derive(Serialize)]
pub(in crate::redactions) struct ProfileExecutionResponse {
    pub(in crate::redactions) id: Uuid,
    pub(super) affected: ProfileAffected,
    pub(super) media_ids: Vec<Uuid>,
    pub(in crate::redactions) register: &'static str,
    pub(super) open_copies: OpenCopies,
}

#[derive(Serialize)]
pub(in crate::redactions) struct ProfileDocumentPreview {
    pub(super) revision_id: Uuid,
    pub(super) visibility: &'static str,
    pub(super) treatment: Option<&'static str>,
    pub(super) elements: Vec<ElementDigest>,
}

#[derive(Serialize)]
pub(in crate::redactions) struct ProfileDraftPreview {
    pub(super) drafts: usize,
    pub(super) unparseable_drafts: usize,
}

#[derive(Serialize)]
pub(in crate::redactions) struct ProfileDryRunResponse {
    pub(super) dry_run_digest: String,
    pub(super) document: Option<ProfileDocumentPreview>,
    pub(super) biography: bool,
    pub(super) display_name: bool,
    pub(super) withdraw_document: bool,
    pub(super) drafts: ProfileDraftPreview,
    pub(super) media_ids: Vec<Uuid>,
    pub(super) implied_sources: Vec<String>,
    pub(super) connectors_to_review: Vec<String>,
    pub(super) open_copies: OpenCopies,
}

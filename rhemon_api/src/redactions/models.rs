// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::Id;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use super::errors::RedactionError;
use crate::media::RemovalReason;

pub(super) const MAX_SELECTED_REVISIONS: usize = 10_000;
pub(super) const MAX_TARGETS: usize = 100;
pub(super) const MAX_MAPPING_PAIRS: usize = 10_000;
pub(super) const MAX_INDEXED_IDS: usize = 2_000_000;
pub(super) const MAX_CLOSURE_VISITS: usize = 50_000_000;
const MAX_CASE_REFERENCE_LENGTH: usize = 100;
const DIGEST_LENGTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Category {
    Copyright,
    Privacy,
    PersonalityRights,
    Illegal,
    Other,
}

impl Category {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Copyright => "copyright",
            Self::Privacy => "privacy",
            Self::PersonalityRights => "personality_rights",
            Self::Illegal => "illegal",
            Self::Other => "other",
        }
    }

    pub(super) fn parse(input: &str) -> Option<Self> {
        [
            Self::Copyright,
            Self::Privacy,
            Self::PersonalityRights,
            Self::Illegal,
            Self::Other,
        ]
        .into_iter()
        .find(|category| category.as_str() == input)
    }

    pub(super) fn removal_reason(self) -> RemovalReason {
        match self {
            Self::Copyright => RemovalReason::Copyright,
            Self::Illegal => RemovalReason::Illegal,
            Self::Privacy | Self::PersonalityRights => RemovalReason::Privacy,
            Self::Other => RemovalReason::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum RevisionSelection {
    All,
    Listed(BTreeSet<Uuid>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ElementSelection {
    Everything,
    Listed(BTreeSet<Id>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ArticleTargets {
    pub(super) revisions: RevisionSelection,
    pub(super) elements: Option<ElementSelection>,
    pub(super) summaries: BTreeSet<Uuid>,
    pub(super) addresses: BTreeSet<Uuid>,
    pub(super) address_change_reasons: BTreeSet<Uuid>,
    pub(super) media: BTreeSet<Uuid>,
}

impl ArticleTargets {
    pub(super) fn to_value(&self) -> Value {
        let mut value = serde_json::Map::new();
        value.insert(
            "revisions".to_owned(),
            match &self.revisions {
                RevisionSelection::All => json!("all"),
                RevisionSelection::Listed(ids) => json!(ids),
            },
        );
        if let Some(elements) = &self.elements {
            value.insert(
                "elements".to_owned(),
                match elements {
                    ElementSelection::Everything => json!("all"),
                    ElementSelection::Listed(ids) => json!(ids.iter().collect::<Vec<_>>()),
                },
            );
        }
        for (key, ids) in [
            ("summaries", &self.summaries),
            ("addresses", &self.addresses),
            ("address_change_reasons", &self.address_change_reasons),
            ("media", &self.media),
        ] {
            if !ids.is_empty() {
                value.insert(key.to_owned(), json!(ids));
            }
        }
        Value::Object(value)
    }
}

#[derive(Debug, Clone)]
pub(super) struct RedactionRequest {
    pub(super) id: Uuid,
    pub(super) category: Category,
    pub(super) case_reference: String,
    pub(super) dry_run: bool,
    pub(super) confirmed: bool,
    pub(super) dry_run_digest: Option<String>,
    pub(super) article: Uuid,
    pub(super) targets: ArticleTargets,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawRequest {
    pub(super) id: Uuid,
    pub(super) category: String,
    pub(super) case_reference: String,
    pub(super) dry_run: bool,
    #[serde(default)]
    pub(super) confirm_irreversible: bool,
    #[serde(default)]
    pub(super) dry_run_digest: Option<String>,
    pub(super) subject: RawSubject,
    pub(super) targets: Value,
}

#[derive(Deserialize)]
pub(super) struct RawSubject {
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) id: Option<Uuid>,
    pub(super) username: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawTargets {
    revisions: Option<Value>,
    elements: Option<Value>,
    #[serde(default)]
    summaries: Vec<Uuid>,
    #[serde(default)]
    addresses: Vec<Uuid>,
    #[serde(default)]
    address_change_reasons: Vec<Uuid>,
    #[serde(default)]
    media: Vec<Uuid>,
}

pub(super) fn invalid(message: &str) -> RedactionError {
    RedactionError::Invalid(message.to_owned())
}

pub(crate) fn is_redaction_case_reference(input: &str) -> bool {
    !input.is_empty()
        && input.len() <= MAX_CASE_REFERENCE_LENGTH
        && input
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

pub(super) fn parse_case_reference(input: &str) -> Result<String, RedactionError> {
    if is_redaction_case_reference(input) {
        Ok(input.to_owned())
    } else {
        Err(invalid(
            "the case reference must have 1 to 100 characters of A-Z, a-z, 0-9, dot, underscore or hyphen",
        ))
    }
}

fn parse_uuid_list(value: &Value) -> Result<BTreeSet<Uuid>, RedactionError> {
    let list = value
        .as_array()
        .ok_or_else(|| invalid("expected a list of identifiers"))?;
    if list.len() > MAX_SELECTED_REVISIONS {
        return Err(RedactionError::TooLarge);
    }
    list.iter()
        .map(|item| {
            item.as_str()
                .and_then(|text| Uuid::try_parse(text).ok())
                .ok_or_else(|| invalid("expected a list of identifiers"))
        })
        .collect()
}

pub(super) fn parse_elements(value: &Value) -> Result<ElementSelection, RedactionError> {
    if value.as_str() == Some("all") {
        return Ok(ElementSelection::Everything);
    }
    let list = value
        .as_array()
        .ok_or_else(|| invalid("elements must be \"all\" or a list of element identifiers"))?;
    if list.len() > MAX_TARGETS {
        return Err(RedactionError::TooLarge);
    }
    let ids = list
        .iter()
        .map(|item| {
            item.as_str()
                .and_then(|text| text.parse::<Id>().ok())
                .ok_or_else(|| invalid("elements must be canonical element identifiers"))
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    if ids.is_empty() {
        return Err(invalid("elements must not be empty"));
    }
    Ok(ElementSelection::Listed(ids))
}

pub(super) fn check_digest(digest: &str) -> bool {
    digest.len() == DIGEST_LENGTH && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl TryFrom<RawRequest> for RedactionRequest {
    type Error = RedactionError;

    fn try_from(raw: RawRequest) -> Result<Self, Self::Error> {
        let category = Category::parse(&raw.category).ok_or_else(|| invalid("unknown category"))?;
        let case_reference = parse_case_reference(&raw.case_reference)?;
        if raw.subject.kind != "article" {
            return Err(invalid("the subject type must be article or profile"));
        }
        let article = raw
            .subject
            .id
            .ok_or_else(|| invalid("the subject needs an id"))?;
        let raw_targets: RawTargets = serde_json::from_value(raw.targets)
            .map_err(|_| invalid("the targets are malformed"))?;
        let elements = raw_targets
            .elements
            .as_ref()
            .map(parse_elements)
            .transpose()?;
        let revisions = match &raw_targets.revisions {
            Some(value) if value.as_str() == Some("all") => RevisionSelection::All,
            Some(value) => RevisionSelection::Listed(parse_uuid_list(value)?),
            None if elements.is_some() => {
                return Err(invalid("elements need a revision selection"));
            }
            None => RevisionSelection::Listed(BTreeSet::new()),
        };
        for list in [
            raw_targets.addresses.len(),
            raw_targets.address_change_reasons.len(),
            raw_targets.media.len(),
        ] {
            if list > MAX_TARGETS {
                return Err(RedactionError::TooLarge);
            }
        }
        if raw_targets.summaries.len() > MAX_SELECTED_REVISIONS {
            return Err(RedactionError::TooLarge);
        }
        let targets = ArticleTargets {
            revisions,
            elements,
            summaries: raw_targets.summaries.into_iter().collect(),
            addresses: raw_targets.addresses.into_iter().collect(),
            address_change_reasons: raw_targets.address_change_reasons.into_iter().collect(),
            media: raw_targets.media.into_iter().collect(),
        };
        let empty = targets.elements.is_none()
            && targets.summaries.is_empty()
            && targets.addresses.is_empty()
            && targets.address_change_reasons.is_empty()
            && targets.media.is_empty();
        if empty {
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
            article,
            targets,
        })
    }
}

#[derive(Serialize)]
pub(super) struct CountsResponse {
    pub(super) redacted_revisions: usize,
    pub(super) remapped_revisions: usize,
    pub(super) drafts: usize,
    pub(super) addresses: usize,
    pub(super) address_change_reasons: usize,
}

#[derive(Serialize)]
pub(super) struct OpenCopies {
    pub(super) articles: Vec<Uuid>,
    pub(super) profiles: Vec<Uuid>,
}

#[derive(Serialize)]
pub(super) struct ExecutionResponse {
    pub(super) id: Uuid,
    pub(super) affected: CountsResponse,
    pub(super) media_ids: Vec<Uuid>,
    pub(super) removed_media_ids: Vec<Uuid>,
    pub(super) register: &'static str,
    pub(super) open_copies: OpenCopies,
}

#[derive(Serialize)]
pub(super) struct ElementDigest {
    pub(super) id: String,
    pub(super) digest: String,
}

#[derive(Serialize)]
pub(super) struct RevisionPreview {
    pub(super) id: Uuid,
    pub(super) created_at: String,
    pub(super) treatment: Option<&'static str>,
    pub(super) has_summary: bool,
    pub(super) redacts_summary: bool,
    pub(super) elements: Vec<ElementDigest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(super) struct RenamedElement {
    pub(super) revision_id: Uuid,
    pub(super) element_id: Uuid,
}

#[derive(Serialize)]
pub(super) struct TranslationToReview {
    pub(super) article_id: Uuid,
    pub(super) source_revision_id: Option<Uuid>,
    pub(super) source_revision_selected: bool,
}

#[derive(Serialize)]
pub(super) struct DraftPreview {
    pub(super) drafts: usize,
    pub(super) unparseable_drafts: usize,
}

#[derive(Serialize)]
pub(super) struct DryRunResponse {
    pub(super) dry_run_digest: String,
    pub(super) revisions: Vec<RevisionPreview>,
    pub(super) head_not_selected_but_holds_target: bool,
    pub(super) drafts: DraftPreview,
    pub(super) media_ids: Vec<Uuid>,
    pub(super) implied_sources: Vec<String>,
    pub(super) connectors_to_review: Vec<String>,
    pub(super) renamed_elements: Vec<RenamedElement>,
    pub(super) open_copies: OpenCopies,
    pub(super) same_slug_addresses: Vec<Uuid>,
    pub(super) translations_to_review: Vec<TranslationToReview>,
}

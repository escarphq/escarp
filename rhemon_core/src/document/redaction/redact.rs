// SPDX-License-Identifier: AGPL-3.0-only

use super::{
    ClearedPresentation, IdMapping, RetirementIndex,
    apply::apply_edits,
    names::clear_names,
    plan::{ImpliedSources, RedactionTargets},
    remap_ids,
    root_entries::remove_root_entries,
};
use crate::document::{Document, DocumentError, ErrorCode, Id, ValidationLevel};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RedactError {
    #[error("the root node cannot be redacted")]
    RootTargeted,
    #[error("identifier {0} has no replacement")]
    MissingReplacement(Id),
    #[error("the heading of section {0} has no frame for a free layout")]
    SectionHeadingWithoutFrame(Id),
    #[error("node {0} has no frame for a free layout and cannot become a marker")]
    UnplaceableTarget(Id),
    #[error("identifier {0} is still in use after the redaction")]
    RetiredIdRemains(Id),
    #[error("the redacted document is invalid: {0}")]
    Invalid(#[from] DocumentError),
}

pub fn redact(
    document: &Document,
    targets: &RedactionTargets,
    mapping: &IdMapping,
) -> Result<Document, RedactError> {
    redact_with_cleared(document, targets, mapping).map(|(redacted, _)| redacted)
}

pub fn redact_with_cleared(
    document: &Document,
    targets: &RedactionTargets,
    mapping: &IdMapping,
) -> Result<(Document, ClearedPresentation), RedactError> {
    redact_at(
        document,
        targets,
        mapping,
        ValidationLevel::Publication,
        ImpliedSources::Include,
    )
}

pub fn redact_draft(
    document: &Document,
    targets: &RedactionTargets,
    mapping: &IdMapping,
) -> Result<Document, RedactError> {
    redact_at(
        document,
        targets,
        mapping,
        ValidationLevel::Draft,
        ImpliedSources::Skip,
    )
    .map(|(redacted, _)| redacted)
}

fn redact_at(
    document: &Document,
    targets: &RedactionTargets,
    mapping: &IdMapping,
    level: ValidationLevel,
    implied: ImpliedSources,
) -> Result<(Document, ClearedPresentation), RedactError> {
    let analysis = RetirementIndex::new(document).analyze(
        &targets.resolve(document),
        implied,
        targets.root_style(),
    )?;
    let mut parts = document.clone().into_parts();
    let cleared_connectors = apply_edits(&mut parts, &analysis.edits)?;
    remove_root_entries(&mut parts, &analysis.edits.removed_root_entries);
    clear_names(&mut parts.nodes, &analysis.unnamed);
    let mut cleared = ClearedPresentation::default();
    cleared.add_names(&analysis.unnamed);
    cleared.add_names(&cleared_connectors);
    cleared.add_descriptions(&cleared_connectors);
    let edited = Document::from_parts(parts);
    let kept = edited.positional_ids();
    if let Some(&missing) = analysis
        .retired
        .iter()
        .find(|&&id| kept.contains(&id) && mapping.get(id).is_none())
    {
        return Err(RedactError::MissingReplacement(missing));
    }
    let value = serde_json::to_value(edited).map_err(|_| {
        DocumentError::new(
            ErrorCode::InvalidDocument,
            None,
            "the redacted document cannot be serialized",
        )
    })?;
    let remapped = remap_ids(&value, mapping);
    let redacted = Document::from_value_with(remapped, document.kind(), level)?.document;
    let remaining = redacted.positional_ids();
    match analysis.retired.iter().find(|id| remaining.contains(id)) {
        Some(&id) => Err(RedactError::RetiredIdRemains(id)),
        None => Ok((redacted, cleared)),
    }
}

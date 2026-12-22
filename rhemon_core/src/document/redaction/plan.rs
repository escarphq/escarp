// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use super::{RedactError, RetirementIndex};
use crate::document::{Document, Id};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedactionTargets {
    Elements(BTreeSet<Id>),
    Everything,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionPlan {
    pub contains_target: bool,
    pub retired: BTreeSet<Id>,
    pub implied_sources: BTreeSet<Id>,
    pub media: BTreeSet<Id>,
    pub root_media: BTreeSet<Id>,
    pub removes_root_style: bool,
    pub attached_connectors: BTreeSet<Id>,
    pub connected_ends: BTreeSet<Id>,
    pub unnamed: BTreeSet<Id>,
}

impl RedactionPlan {
    pub fn new(document: &Document, targets: &RedactionTargets) -> Result<Self, RedactError> {
        RetirementIndex::new(document)
            .analyze(
                &targets.resolve(document),
                ImpliedSources::Include,
                targets.root_style(),
            )
            .map(Self::from)
    }
}

impl From<Analysis> for RedactionPlan {
    fn from(analysis: Analysis) -> Self {
        let unnamed = analysis
            .unnamed
            .difference(&analysis.retired)
            .copied()
            .collect();
        Self {
            contains_target: analysis.contains_target,
            retired: analysis.retired,
            implied_sources: analysis.implied_sources,
            media: analysis.media,
            root_media: analysis.root_media,
            removes_root_style: analysis.edits.removes_root_style,
            attached_connectors: analysis.attached_connectors,
            connected_ends: analysis.connected_ends,
            unnamed,
        }
    }
}

impl RedactionTargets {
    pub(super) fn root_style(&self) -> RootStyle {
        match self {
            Self::Elements(_) => RootStyle::Keep,
            Self::Everything => RootStyle::Remove,
        }
    }

    pub(super) fn resolve(&self, document: &Document) -> BTreeSet<Id> {
        match self {
            Self::Elements(ids) => ids.clone(),
            Self::Everything => {
                let mut ids = document.positional_ids();
                ids.remove(&document.root());
                ids
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ImpliedSources {
    Include,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RootStyle {
    Keep,
    Remove,
}

#[derive(Debug, Default)]
pub(super) struct Edits {
    pub(super) replaced_nodes: BTreeSet<Id>,
    pub(super) redacted_contents: BTreeSet<Id>,
    pub(super) replaced_lists: BTreeSet<Id>,
    pub(super) replaced_citations: BTreeSet<Id>,
    pub(super) redacted_sources: BTreeSet<Id>,
    pub(super) removed_connectors: BTreeSet<Id>,
    pub(super) removed_root_entries: BTreeSet<Id>,
    pub(super) removes_root_style: bool,
}

pub(super) struct Analysis {
    pub(super) edits: Edits,
    pub(super) contains_target: bool,
    pub(super) retired: BTreeSet<Id>,
    pub(super) implied_sources: BTreeSet<Id>,
    pub(super) media: BTreeSet<Id>,
    pub(super) root_media: BTreeSet<Id>,
    pub(super) attached_connectors: BTreeSet<Id>,
    pub(super) connected_ends: BTreeSet<Id>,
    pub(super) unnamed: BTreeSet<Id>,
}

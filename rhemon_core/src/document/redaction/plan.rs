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
}

impl RedactionPlan {
    pub fn new(document: &Document, targets: &RedactionTargets) -> Result<Self, RedactError> {
        RetirementIndex::new(document).retire(&targets.resolve(document))
    }
}

impl RedactionTargets {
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

#[derive(Debug, Default)]
pub(super) struct Edits {
    pub(super) replaced_nodes: BTreeSet<Id>,
    pub(super) redacted_contents: BTreeSet<Id>,
    pub(super) replaced_lists: BTreeSet<Id>,
    pub(super) replaced_citations: BTreeSet<Id>,
    pub(super) redacted_sources: BTreeSet<Id>,
}

pub(super) struct Analysis {
    pub(super) edits: Edits,
    pub(super) contains_target: bool,
    pub(super) retired: BTreeSet<Id>,
    pub(super) implied_sources: BTreeSet<Id>,
    pub(super) media: BTreeSet<Id>,
}

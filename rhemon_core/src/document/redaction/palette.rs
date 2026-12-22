// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeSet, HashSet};

use crate::document::{Document, Id, NodeKind, canonical::Parts};

pub(super) fn swatch_ids(document: &Document) -> impl Iterator<Item = Id> + '_ {
    document
        .node(document.root())
        .into_iter()
        .flat_map(|root| root.kind.palette())
        .map(|swatch| swatch.id)
}

pub(super) fn targeted_swatches(swatches: &BTreeSet<Id>, targets: &BTreeSet<Id>) -> BTreeSet<Id> {
    swatches.intersection(targets).copied().collect()
}

pub(super) fn remove_swatches(parts: &mut Parts, removed: &BTreeSet<Id>) {
    if let Some(palette) = parts
        .nodes
        .get_mut(&parts.root)
        .and_then(|root| root.kind.palette_mut())
    {
        palette.retain(|swatch| !removed.contains(&swatch.id));
    }
}

pub(super) fn rewrite_retired_swatches(parts: &mut Parts, head: &Document, fresh: &HashSet<Id>) {
    let head_palette = head
        .node(head.root())
        .map(|root| root.kind.palette())
        .unwrap_or_default();
    let Some(palette) = parts
        .nodes
        .get_mut(&parts.root)
        .and_then(|root| root.kind.palette_mut())
    else {
        return;
    };
    *palette = palette
        .drain(..)
        .filter_map(|swatch| {
            if !fresh.contains(&swatch.id) {
                return Some(swatch);
            }
            head_palette
                .iter()
                .find(|head_swatch| head_swatch.id == swatch.id)
                .cloned()
        })
        .collect();
}

pub(super) fn retain_head_swatches(kind: &mut NodeKind, head_kind: &NodeKind) {
    let head_palette = head_kind.palette();
    if let Some(palette) = kind.palette_mut() {
        palette.retain(|swatch| head_palette.contains(swatch));
    }
}

// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeSet, HashSet};

use crate::document::{Document, Id, NodeKind, StylePreset, Swatch, canonical::Parts};

trait RootEntry: Clone + PartialEq {
    fn id(&self) -> Id;
}

impl RootEntry for Swatch {
    fn id(&self) -> Id {
        self.id
    }
}

impl RootEntry for StylePreset {
    fn id(&self) -> Id {
        self.id
    }
}

pub(super) fn root_entry_ids(document: &Document) -> impl Iterator<Item = Id> + '_ {
    document.node(document.root()).into_iter().flat_map(|root| {
        let swatches = root.kind.palette().iter().map(RootEntry::id);
        swatches.chain(root.kind.style_presets().iter().map(RootEntry::id))
    })
}

pub(super) fn targeted_root_entries(
    entries: &BTreeSet<Id>,
    targets: &BTreeSet<Id>,
) -> BTreeSet<Id> {
    entries.intersection(targets).copied().collect()
}

pub(super) fn remove_root_entries(parts: &mut Parts, removed: &BTreeSet<Id>) {
    if let Some(root) = parts.nodes.get_mut(&parts.root) {
        let is_kept = |id: Id| !removed.contains(&id);
        if let Some(palette) = root.kind.palette_mut() {
            palette.retain(|swatch| is_kept(swatch.id));
        }
        if let Some(presets) = root.kind.style_presets_mut() {
            presets.retain(|preset| is_kept(preset.id));
        }
    }
    drop_dangling_style_preset_hints(parts);
}

pub(super) fn rewrite_retired_root_entries(
    parts: &mut Parts,
    head: &Document,
    fresh: &HashSet<Id>,
) {
    let head_kind = head.node(head.root()).map(|root| &root.kind);
    if let Some(root) = parts.nodes.get_mut(&parts.root) {
        if let Some(palette) = root.kind.palette_mut() {
            let head_palette = head_kind.map(NodeKind::palette).unwrap_or_default();
            take_retired_from_head(palette, head_palette, fresh);
        }
        if let Some(presets) = root.kind.style_presets_mut() {
            let head_presets = head_kind.map(NodeKind::style_presets).unwrap_or_default();
            take_retired_from_head(presets, head_presets, fresh);
        }
    }
    drop_dangling_style_preset_hints(parts);
}

pub(super) fn retain_head_root_entries(kind: &mut NodeKind, head_kind: &NodeKind) {
    if let Some(palette) = kind.palette_mut() {
        retain_head_entries(palette, head_kind.palette());
    }
    if let Some(presets) = kind.style_presets_mut() {
        retain_head_entries(presets, head_kind.style_presets());
    }
}

pub(super) fn clear_root_entries(kind: &mut NodeKind) {
    if let Some(palette) = kind.palette_mut() {
        palette.clear();
    }
    if let Some(presets) = kind.style_presets_mut() {
        presets.clear();
    }
}

pub(super) fn drop_dangling_style_preset_hints(parts: &mut Parts) {
    let presets: Vec<Id> = parts
        .nodes
        .get(&parts.root)
        .map(|root| {
            root.kind
                .style_presets()
                .iter()
                .map(RootEntry::id)
                .collect()
        })
        .unwrap_or_default();
    for node in parts.nodes.values_mut() {
        node.style_preset = node.style_preset.filter(|hint| presets.contains(hint));
    }
}

fn take_retired_from_head<T: RootEntry>(entries: &mut Vec<T>, head: &[T], fresh: &HashSet<Id>) {
    entries.retain_mut(|entry| {
        if !fresh.contains(&entry.id()) {
            return true;
        }
        match head.iter().find(|head_entry| head_entry.id() == entry.id()) {
            Some(head_entry) => {
                entry.clone_from(head_entry);
                true
            }
            None => false,
        }
    });
}

fn retain_head_entries<T: PartialEq>(entries: &mut Vec<T>, head: &[T]) {
    entries.retain(|entry| head.contains(entry));
}

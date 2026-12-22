// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, BTreeSet};

use super::root_entries::root_entry_ids;
use crate::document::{
    Block, BlockKind, Document, Id, Inline, InlineKind, Node, NodeKind,
    content::{Content, contents},
};

pub(super) fn citations(inlines: &[Inline]) -> impl Iterator<Item = (Id, &[Id])> {
    inlines.iter().filter_map(|inline| match &inline.kind {
        InlineKind::Citation { id, sources, .. } => Some((*id, sources.as_slice())),
        _ => None,
    })
}

fn content_element_ids(node: &Node) -> Vec<Id> {
    match &node.kind {
        NodeKind::Text { blocks } => blocks
            .iter()
            .flat_map(|block| match &block.kind {
                BlockKind::Paragraph { id, .. } | BlockKind::Quote { id, .. } => vec![*id],
                BlockKind::List { id, items, .. } => std::iter::once(*id)
                    .chain(items.iter().map(|item| item.id))
                    .collect(),
                BlockKind::Unknown { .. } => Vec::new(),
            })
            .collect(),
        NodeKind::Facts { entries } => entries.iter().map(|entry| entry.id).collect(),
        NodeKind::Table(table) => table.cells().map(|cell| cell.id).collect(),
        NodeKind::Article { .. }
        | NodeKind::Profile { .. }
        | NodeKind::Section { .. }
        | NodeKind::Group { .. }
        | NodeKind::Heading { .. }
        | NodeKind::Figure { .. }
        | NodeKind::Chart(_)
        | NodeKind::Formula(_)
        | NodeKind::Shape { .. }
        | NodeKind::Path(_)
        | NodeKind::Connector(_)
        | NodeKind::Redacted
        | NodeKind::Unknown { .. } => Vec::new(),
    }
}

pub(super) fn inner_element_ids(node_id: Id, node: &Node) -> Vec<Id> {
    let mut ids = content_element_ids(node);
    ids.extend(
        contents(node_id, node)
            .iter()
            .flat_map(|content| citations(content.inlines).map(|(id, _)| id)),
    );
    ids
}

impl Document {
    pub fn positional_ids(&self) -> BTreeSet<Id> {
        let mut ids: BTreeSet<Id> = self.sources().keys().copied().collect();
        for (&id, node) in self.nodes() {
            ids.insert(id);
            ids.extend(inner_element_ids(id, node));
        }
        ids.extend(root_entry_ids(self));
        ids
    }

    pub fn marker_owners(&self) -> BTreeSet<Id> {
        let mut owners: BTreeSet<Id> = self
            .sources()
            .iter()
            .filter(|(_, source)| source.is_redacted())
            .map(|(&id, _)| id)
            .collect();
        for (&id, node) in self.nodes() {
            if matches!(node.kind, NodeKind::Redacted) {
                owners.insert(id);
            }
            owners.extend(
                contents(id, node)
                    .into_iter()
                    .filter(|content| holds_redaction(content.inlines))
                    .map(|content| content.owner),
            );
        }
        owners
    }

    pub fn removed_ids(&self) -> BTreeSet<Id> {
        let mut removed: BTreeSet<Id> = self
            .sources()
            .iter()
            .filter(|(_, source)| source.is_redacted())
            .map(|(&id, _)| id)
            .collect();
        for (&id, node) in self.nodes() {
            match &node.kind {
                NodeKind::Redacted => {
                    removed.insert(id);
                }
                NodeKind::Heading { content } if is_removed(content) => {
                    removed.insert(id);
                }
                NodeKind::Text { blocks } => {
                    let mut readable = false;
                    for block in blocks {
                        readable |= !collect_removed_block(block, &mut removed);
                    }
                    if !readable {
                        removed.insert(id);
                    }
                }
                NodeKind::Facts { entries } => {
                    let mut readable = false;
                    for entry in entries {
                        if is_removed(&entry.label) && is_removed(&entry.value) {
                            removed.insert(entry.id);
                        } else {
                            readable = true;
                        }
                    }
                    if !readable {
                        removed.insert(id);
                    }
                }
                NodeKind::Table(table) => {
                    let mut readable = !table.caption.as_deref().is_none_or(is_removed);
                    for cell in table.cells() {
                        if is_removed(&cell.content) {
                            removed.insert(cell.id);
                        } else {
                            readable = true;
                        }
                    }
                    if !readable {
                        removed.insert(id);
                    }
                }
                NodeKind::Heading { .. }
                | NodeKind::Article { .. }
                | NodeKind::Profile { .. }
                | NodeKind::Section { .. }
                | NodeKind::Group { .. }
                | NodeKind::Figure { .. }
                | NodeKind::Chart(_)
                | NodeKind::Formula(_)
                | NodeKind::Shape { .. }
                | NodeKind::Path(_)
                | NodeKind::Connector(_)
                | NodeKind::Unknown { .. } => {}
            }
        }
        removed
    }

    pub fn is_fully_removed(&self) -> bool {
        self.holds_only_removed_elements()
            && !self.holds_root_style()
            && self
                .nodes()
                .values()
                .all(|node| node.style.is_none() && node.name.is_none() && node.extra.is_empty())
    }

    pub fn holds_only_removed_elements(&self) -> bool {
        let mut remaining = self.positional_ids();
        remaining.remove(&self.root());
        remaining.is_subset(&self.removed_ids())
    }
}

fn collect_removed_block(block: &Block, removed: &mut BTreeSet<Id>) -> bool {
    match &block.kind {
        BlockKind::Paragraph { id, content } => {
            let is_block_removed = is_removed(content);
            if is_block_removed {
                removed.insert(*id);
            }
            is_block_removed
        }
        BlockKind::Quote {
            id,
            content,
            attribution,
        } => {
            let is_block_removed =
                is_removed(content) && attribution.as_deref().is_none_or(is_removed);
            if is_block_removed {
                removed.insert(*id);
            }
            is_block_removed
        }
        BlockKind::List { id, items, .. } => {
            let mut readable = false;
            for item in items {
                if is_removed(&item.content) {
                    removed.insert(item.id);
                } else {
                    readable = true;
                }
            }
            if !readable {
                removed.insert(*id);
            }
            !readable
        }
        BlockKind::Unknown { .. } => false,
    }
}

pub(super) fn holds_retired_content(
    nodes: &BTreeMap<Id, Node>,
    root: Id,
    is_retired: impl Fn(Id) -> bool + Copy,
) -> bool {
    subtree(nodes, root).into_iter().any(|(id, node)| {
        is_retired(id)
            || contents(id, node)
                .iter()
                .any(|content| is_retired_content(content, is_retired))
    })
}

pub(super) fn loses_content(
    nodes: &BTreeMap<Id, Node>,
    root: Id,
    is_retired: impl Fn(Id) -> bool + Copy,
) -> bool {
    is_retired(root)
        || holds_retired_content(nodes, root, is_retired)
            && !subtree(nodes, root)
                .into_iter()
                .any(|(id, node)| !is_retired(id) && keeps_content(id, node, is_retired))
}

fn keeps_content(id: Id, node: &Node, is_retired: impl Fn(Id) -> bool + Copy) -> bool {
    match &node.kind {
        NodeKind::Figure { .. } | NodeKind::Chart(_) | NodeKind::Formula(_) => true,
        NodeKind::Path(path) => !path.alt.is_empty(),
        NodeKind::Unknown { children, .. } => children.is_none(),
        NodeKind::Heading { .. }
        | NodeKind::Text { .. }
        | NodeKind::Facts { .. }
        | NodeKind::Table(_) => contents(id, node).iter().any(|content| {
            !is_retired_content(content, is_retired) && !content.inlines.iter().all(is_redaction)
        }),
        NodeKind::Article { .. }
        | NodeKind::Profile { .. }
        | NodeKind::Section { .. }
        | NodeKind::Group { .. }
        | NodeKind::Shape { .. }
        | NodeKind::Connector(_)
        | NodeKind::Redacted => false,
    }
}

fn is_retired_content(content: &Content, is_retired: impl Fn(Id) -> bool) -> bool {
    is_retired(content.owner) || content.list.is_some_and(is_retired)
}

fn subtree(nodes: &BTreeMap<Id, Node>, root: Id) -> Vec<(Id, &Node)> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(id) = pending.pop() {
        if let Some(node) = nodes.get(&id) {
            found.push((id, node));
            pending.extend_from_slice(node.children());
        }
    }
    found
}

pub(super) fn is_removed(inlines: &[Inline]) -> bool {
    !inlines.is_empty() && inlines.iter().all(is_redaction)
}

pub(super) fn holds_redaction(inlines: &[Inline]) -> bool {
    inlines.iter().any(is_redaction)
}

fn is_redaction(inline: &Inline) -> bool {
    matches!(inline.kind, InlineKind::Redaction)
}

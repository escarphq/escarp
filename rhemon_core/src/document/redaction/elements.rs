// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use crate::document::{Block, BlockKind, Document, Id, Inline, InlineKind, Node, NodeKind};

pub(super) struct Content<'a> {
    pub(super) owner: Id,
    pub(super) inlines: &'a [Inline],
}

pub(super) fn contents(node_id: Id, node: &Node) -> Vec<Content<'_>> {
    let content = |owner, inlines| Content { owner, inlines };
    match &node.kind {
        NodeKind::Heading { content: inlines } => vec![content(node_id, inlines)],
        NodeKind::Text { blocks } => blocks.iter().flat_map(block_contents).collect(),
        NodeKind::Figure { caption, .. } => caption
            .iter()
            .map(|caption| content(node_id, caption))
            .collect(),
        NodeKind::Facts { entries } => entries
            .iter()
            .flat_map(|entry| {
                [
                    content(entry.id, &entry.label),
                    content(entry.id, &entry.value),
                ]
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn block_contents(block: &Block) -> Vec<Content<'_>> {
    match &block.kind {
        BlockKind::Paragraph { id, content } => vec![Content {
            owner: *id,
            inlines: content,
        }],
        BlockKind::List { items, .. } => items
            .iter()
            .map(|item| Content {
                owner: item.id,
                inlines: &item.content,
            })
            .collect(),
        BlockKind::Unknown { .. } => Vec::new(),
    }
}

pub(super) fn contents_mut(node: &mut Node) -> Vec<&mut Vec<Inline>> {
    match &mut node.kind {
        NodeKind::Heading { content } => vec![content],
        NodeKind::Text { blocks } => blocks.iter_mut().flat_map(block_contents_mut).collect(),
        NodeKind::Figure { caption, .. } => caption.iter_mut().collect(),
        NodeKind::Facts { entries } => entries
            .iter_mut()
            .flat_map(|entry| [&mut entry.label, &mut entry.value])
            .collect(),
        _ => Vec::new(),
    }
}

fn block_contents_mut(block: &mut Block) -> Vec<&mut Vec<Inline>> {
    match &mut block.kind {
        BlockKind::Paragraph { content, .. } => vec![content],
        BlockKind::List { items, .. } => items.iter_mut().map(|item| &mut item.content).collect(),
        BlockKind::Unknown { .. } => Vec::new(),
    }
}

pub(super) fn citations(inlines: &[Inline]) -> impl Iterator<Item = (Id, &[Id])> {
    inlines.iter().filter_map(|inline| match &inline.kind {
        InlineKind::Citation { id, sources, .. } => Some((*id, sources.as_slice())),
        _ => None,
    })
}

pub(super) fn block_ids(node: &Node) -> Vec<Id> {
    match &node.kind {
        NodeKind::Text { blocks } => blocks
            .iter()
            .flat_map(|block| match &block.kind {
                BlockKind::Paragraph { id, .. } => vec![*id],
                BlockKind::List { id, items, .. } => std::iter::once(*id)
                    .chain(items.iter().map(|item| item.id))
                    .collect(),
                BlockKind::Unknown { .. } => Vec::new(),
            })
            .collect(),
        NodeKind::Facts { entries } => entries.iter().map(|entry| entry.id).collect(),
        _ => Vec::new(),
    }
}

pub(super) fn inner_element_ids(node_id: Id, node: &Node) -> Vec<Id> {
    let mut ids = block_ids(node);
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
                _ => {}
            }
        }
        removed
    }

    pub fn is_fully_removed(&self) -> bool {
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

fn is_removed(inlines: &[Inline]) -> bool {
    !inlines.is_empty()
        && inlines
            .iter()
            .all(|inline| matches!(inline.kind, InlineKind::Redaction))
}

pub(super) fn holds_redaction(inlines: &[Inline]) -> bool {
    inlines
        .iter()
        .any(|inline| matches!(inline.kind, InlineKind::Redaction))
}

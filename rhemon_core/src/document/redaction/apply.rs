// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::Map;

use super::{RedactError, elements::contents_mut, plan::Edits};
use crate::document::{
    Block, BlockKind, Breakpoint, DocumentError, ErrorCode, Frame, Id, Inline, InlineKind, Node,
    NodeKind, canonical::Parts,
};

pub(super) type Containers = HashMap<Id, Id>;

pub(super) fn apply_edits(parts: &mut Parts, edits: &Edits) -> Result<(), RedactError> {
    let containers = layout_containers(parts);
    let markers = edits
        .replaced_nodes
        .iter()
        .map(|&id| Ok((id, marker_node(parts, id, &containers)?)))
        .collect::<Result<Vec<_>, RedactError>>()?;
    for (id, marker) in markers {
        replace_with_marker(parts, id, marker);
    }
    for (&id, node) in &mut parts.nodes {
        if !edits.replaced_nodes.contains(&id) {
            apply_to_node(id, node, edits);
        }
    }
    for &id in &edits.redacted_sources {
        if let Some(source) = parts.sources.get_mut(&id) {
            *source = crate::document::Source::Redacted;
        }
    }
    drop_locators_of_redacted_sources(parts);
    Ok(())
}

pub(super) fn layout_containers(parts: &Parts) -> Containers {
    let mut containers = Containers::new();
    let mut pending = vec![(parts.root, parts.root)];
    while let Some((id, container)) = pending.pop() {
        let Some(node) = parts.nodes.get(&id) else {
            continue;
        };
        let inner = if node.kind.is_layout_container() {
            id
        } else {
            container
        };
        for &child in node.children() {
            containers.insert(child, inner);
            pending.push((child, inner));
        }
    }
    containers
}

pub(super) fn marker_node(
    parts: &Parts,
    id: Id,
    containers: &Containers,
) -> Result<Node, RedactError> {
    let Some(node) = parts.nodes.get(&id) else {
        return Err(missing_node(id));
    };
    let frames = match &node.kind {
        NodeKind::Section { children } => section_frames(parts, id, children, containers)?,
        _ => {
            let placed = free_breakpoints(parts, id, containers)
                .all(|breakpoint| node.frames.contains_key(&breakpoint));
            if !placed {
                return Err(RedactError::UnplaceableTarget(id));
            }
            bare_frames(&node.frames)
        }
    };
    Ok(Node {
        kind: NodeKind::Redacted,
        frames,
        extra: Map::new(),
    })
}

fn free_breakpoints<'a>(
    parts: &'a Parts,
    node: Id,
    containers: &Containers,
) -> impl Iterator<Item = Breakpoint> + 'a {
    containers
        .get(&node)
        .and_then(|container| parts.nodes.get(container))
        .and_then(|container| container.kind.layouts())
        .into_iter()
        .flatten()
        .filter(|(_, layout)| layout.kind.is_free())
        .map(|(&breakpoint, _)| breakpoint)
}

fn section_frames(
    parts: &Parts,
    section: Id,
    children: &[Id],
    containers: &Containers,
) -> Result<BTreeMap<Breakpoint, Frame>, RedactError> {
    let heading = children.first().and_then(|id| parts.nodes.get(id));
    let mut frames = BTreeMap::new();
    for breakpoint in free_breakpoints(parts, section, containers) {
        let frame = heading
            .and_then(|heading| heading.frames.get(&breakpoint))
            .ok_or(RedactError::SectionHeadingWithoutFrame(section))?;
        frames.insert(breakpoint, bare_frame(frame));
    }
    Ok(frames)
}

fn bare_frame(frame: &Frame) -> Frame {
    Frame {
        extra: Map::new(),
        ..frame.clone()
    }
}

fn bare_frames(frames: &BTreeMap<Breakpoint, Frame>) -> BTreeMap<Breakpoint, Frame> {
    frames
        .iter()
        .map(|(&breakpoint, frame)| (breakpoint, bare_frame(frame)))
        .collect()
}

pub(super) fn mark_heading(node: &mut Node) {
    node.kind = NodeKind::Heading {
        content: vec![redaction_inline()],
    };
    node.frames = bare_frames(&node.frames);
    node.extra.clear();
}

pub(super) fn replace_with_marker(parts: &mut Parts, id: Id, marker: Node) {
    let mut pending: Vec<Id> = parts
        .nodes
        .get(&id)
        .map(|node| node.children().to_vec())
        .unwrap_or_default();
    while let Some(descendant) = pending.pop() {
        if let Some(node) = parts.nodes.remove(&descendant) {
            pending.extend_from_slice(node.children());
        }
    }
    parts.nodes.insert(id, marker);
}

pub(super) fn redaction_inline() -> Inline {
    Inline {
        kind: InlineKind::Redaction,
        extra: Map::new(),
    }
}

pub(super) fn marker_paragraph(id: Id) -> Block {
    Block {
        kind: BlockKind::Paragraph {
            id,
            content: vec![redaction_inline()],
        },
        extra: Map::new(),
    }
}

fn apply_to_node(id: Id, node: &mut Node, edits: &Edits) {
    if matches!(node.kind, NodeKind::Heading { .. }) && edits.redacted_contents.contains(&id) {
        mark_heading(node);
        return;
    }
    match &mut node.kind {
        NodeKind::Heading { content } => replace_citations(content, edits),
        NodeKind::Text { blocks } => blocks
            .iter_mut()
            .for_each(|block| apply_to_block(block, edits)),
        NodeKind::Facts { entries } => {
            for entry in entries {
                if edits.redacted_contents.contains(&entry.id) {
                    entry.label = vec![redaction_inline()];
                    entry.value = vec![redaction_inline()];
                    entry.extra.clear();
                } else {
                    replace_citations(&mut entry.label, edits);
                    replace_citations(&mut entry.value, edits);
                }
            }
        }
        NodeKind::Figure {
            caption: Some(caption),
            ..
        } => replace_citations(caption, edits),
        _ => {}
    }
}

fn apply_to_block(block: &mut Block, edits: &Edits) {
    if let BlockKind::List { id, .. } = &block.kind
        && edits.replaced_lists.contains(id)
    {
        *block = marker_paragraph(*id);
        return;
    }
    match &mut block.kind {
        BlockKind::Paragraph { id, content } => {
            if edits.redacted_contents.contains(id) {
                *content = vec![redaction_inline()];
                block.extra.clear();
            } else {
                replace_citations(content, edits);
            }
        }
        BlockKind::List { items, .. } => {
            for item in items {
                if edits.redacted_contents.contains(&item.id) {
                    item.content = vec![redaction_inline()];
                    item.extra.clear();
                } else {
                    replace_citations(&mut item.content, edits);
                }
            }
        }
        BlockKind::Unknown { .. } => {}
    }
}

fn replace_citations(content: &mut [Inline], edits: &Edits) {
    for inline in content {
        if let InlineKind::Citation { id, .. } = &inline.kind
            && edits.replaced_citations.contains(id)
        {
            *inline = redaction_inline();
        }
    }
}

pub(super) fn drop_locators_of_redacted_sources(parts: &mut Parts) {
    let redacted: HashSet<Id> = parts
        .sources
        .iter()
        .filter(|(_, source)| source.is_redacted())
        .map(|(&id, _)| id)
        .collect();
    for node in parts.nodes.values_mut() {
        for content in contents_mut(node) {
            for inline in content.iter_mut() {
                if let InlineKind::Citation {
                    sources, locator, ..
                } = &mut inline.kind
                    && sources.iter().all(|source| redacted.contains(source))
                {
                    *locator = None;
                }
            }
        }
    }
}

fn missing_node(id: Id) -> RedactError {
    RedactError::Invalid(DocumentError::new(
        ErrorCode::MissingNode,
        Some(id),
        "the node does not exist",
    ))
}

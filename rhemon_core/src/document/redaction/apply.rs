// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde_json::Map;

use super::{RedactError, elements::loses_content, plan::Edits, root::clear_root_style};
use crate::document::{
    Block, BlockKind, Breakpoint, CellLook, Chart, DocumentError, ErrorCode, Formula, Frame, Id,
    Inline, InlineKind, Node, NodeKind, TableCell, canonical::Parts, content::contents_mut,
};

pub(super) type Containers = HashMap<Id, Id>;

pub(super) fn apply_edits(parts: &mut Parts, edits: &Edits) -> Result<Vec<Id>, RedactError> {
    let containers = layout_containers(parts);
    let markers = edits
        .replaced_nodes
        .iter()
        .map(|&id| Ok((id, marker_node(parts, id, &containers)?)))
        .collect::<Result<Vec<_>, RedactError>>()?;
    for (id, marker) in markers {
        replace_with_marker(parts, id, marker);
    }
    remove_connectors(parts, &edits.removed_connectors);
    if edits.removes_root_style {
        clear_root_style(parts);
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
    let is_retired = |id: Id| {
        edits.replaced_nodes.contains(&id)
            || edits.redacted_contents.contains(&id)
            || edits.replaced_lists.contains(&id)
    };
    let cleared = find_connections(&parts.nodes, |end| {
        loses_content(&parts.nodes, end, is_retired)
    });
    for id in &cleared {
        if let Some(node) = parts.nodes.get_mut(id) {
            clear_connection(node);
        }
    }
    Ok(cleared)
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
        style: None,
        style_preset: None,
        name: None,
        locked: false,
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
    node.style = None;
    node.style_preset = None;
    node.name = None;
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

pub(super) fn remove_connectors(parts: &mut Parts, connectors: &BTreeSet<Id>) {
    if connectors.is_empty() {
        return;
    }
    parts.nodes.retain(|id, _| !connectors.contains(id));
    for node in parts.nodes.values_mut() {
        if let Some(children) = node.children_mut() {
            children.retain(|child| !connectors.contains(child));
        }
    }
}

pub(super) fn redact_cell(cell: &mut TableCell) {
    cell.content = vec![redaction_inline()];
    cell.look = CellLook::default();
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
        NodeKind::Table(table) => {
            replace_optional_citations(&mut table.caption, edits);
            for cell in table.cells_mut() {
                if edits.redacted_contents.contains(&cell.id) {
                    redact_cell(cell);
                } else {
                    replace_citations(&mut cell.content, edits);
                }
            }
        }
        NodeKind::Figure { caption, .. }
        | NodeKind::Chart(Chart { caption, .. })
        | NodeKind::Formula(Formula { caption, .. }) => replace_optional_citations(caption, edits),
        NodeKind::Article { .. }
        | NodeKind::Profile { .. }
        | NodeKind::Section { .. }
        | NodeKind::Group { .. }
        | NodeKind::Shape { .. }
        | NodeKind::Path(_)
        | NodeKind::Connector(_)
        | NodeKind::Redacted
        | NodeKind::Unknown { .. } => {}
    }
}

fn apply_to_block(block: &mut Block, edits: &Edits) {
    let replaced = match &block.kind {
        BlockKind::List { id, .. } if edits.replaced_lists.contains(id) => Some(*id),
        BlockKind::Quote { id, .. } if edits.redacted_contents.contains(id) => Some(*id),
        _ => None,
    };
    if let Some(id) = replaced {
        *block = marker_paragraph(id);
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
        BlockKind::Quote {
            content,
            attribution,
            ..
        } => {
            replace_citations(content, edits);
            replace_optional_citations(attribution, edits);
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

fn replace_optional_citations(caption: &mut Option<Vec<Inline>>, edits: &Edits) {
    if let Some(caption) = caption {
        replace_citations(caption, edits);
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

pub(super) fn find_connections(
    nodes: &BTreeMap<Id, Node>,
    is_affected: impl Fn(Id) -> bool,
) -> Vec<Id> {
    let connections: Vec<(Id, [Id; 2])> = nodes
        .iter()
        .filter_map(|(&id, node)| match &node.kind {
            NodeKind::Connector(connector) => Some((id, connector.end_nodes())),
            _ => None,
        })
        .collect();
    let mut affected_ends: HashSet<Id> = connections
        .iter()
        .flat_map(|(_, ends)| ends)
        .copied()
        .collect();
    affected_ends.retain(|&end| is_affected(end));
    connections
        .into_iter()
        .filter(|(_, ends)| ends.iter().any(|end| affected_ends.contains(end)))
        .map(|(id, _)| id)
        .collect()
}

pub(super) fn clear_connection(node: &mut Node) {
    if let NodeKind::Connector(connector) = &mut node.kind {
        connector.clear_description();
    }
    node.name = None;
    node.extra.clear();
}

fn missing_node(id: Id) -> RedactError {
    RedactError::Invalid(DocumentError::new(
        ErrorCode::MissingNode,
        Some(id),
        "the node does not exist",
    ))
}

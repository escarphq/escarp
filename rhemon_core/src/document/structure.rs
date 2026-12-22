// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, HashMap, HashSet};

use super::{
    Breakpoint, Connector, Document, DocumentError, DocumentKind, ErrorCode, Id, Layout, Node,
    NodeKind,
    limits::{MAX_SECTION_DEPTH, MAX_TREE_DEPTH},
    style_presets::validate_style_preset_hints,
};

pub(super) fn validate_structure(
    document: &Document,
    kind: DocumentKind,
) -> Result<(), DocumentError> {
    validate_root(document, kind)?;
    let parents = collect_parents(document)?;
    validate_reachability(document, &parents)?;
    validate_tree_depth(document)?;
    for (&id, node) in document.nodes() {
        validate_children(document, id, node)?;
        if let NodeKind::Connector(connector) = &node.kind {
            validate_connector(document, id, connector)?;
        }
    }
    validate_frames(document)?;
    validate_section_depth(document)?;
    validate_style_preset_hints(document)
}

fn validate_root(document: &Document, kind: DocumentKind) -> Result<(), DocumentError> {
    let root = document.root();
    let Some(node) = document.node(root) else {
        return Err(DocumentError::new(
            ErrorCode::MissingNode,
            Some(root),
            "the root node does not exist",
        ));
    };
    if DocumentKind::of_root(&node.kind) != Some(kind) {
        return Err(DocumentError::new(
            ErrorCode::InvalidRoot,
            Some(root),
            format!("the root node must have the type `{}`", kind.root_type()),
        ));
    }
    Ok(())
}

fn collect_parents(document: &Document) -> Result<HashMap<Id, Id>, DocumentError> {
    let mut parents = HashMap::with_capacity(document.nodes().len());
    for (&parent, node) in document.nodes() {
        for &child in node.children() {
            if document.node(child).is_none() {
                return Err(DocumentError::new(
                    ErrorCode::MissingNode,
                    Some(parent),
                    format!("child {child} does not exist"),
                ));
            }
            if child == document.root() {
                return Err(DocumentError::new(
                    ErrorCode::Cycle,
                    Some(parent),
                    "the root node cannot be a child",
                ));
            }
            if parents.insert(child, parent).is_some() {
                return Err(DocumentError::new(
                    ErrorCode::MultipleParents,
                    Some(child),
                    format!("node {child} is listed as a child more than once"),
                ));
            }
        }
    }
    Ok(parents)
}

fn validate_reachability(
    document: &Document,
    parents: &HashMap<Id, Id>,
) -> Result<(), DocumentError> {
    let mut reachable = HashSet::with_capacity(document.nodes().len());
    let mut pending = vec![document.root()];
    while let Some(id) = pending.pop() {
        reachable.insert(id);
        if let Some(node) = document.node(id) {
            pending.extend_from_slice(node.children());
        }
    }
    let Some(&unreachable) = document.nodes().keys().find(|id| !reachable.contains(id)) else {
        return Ok(());
    };
    let mut current = unreachable;
    for _ in 0..document.nodes().len() {
        let Some(&parent) = parents.get(&current) else {
            return Err(DocumentError::new(
                ErrorCode::OrphanNode,
                Some(current),
                format!("node {current} is not reachable from the root node"),
            ));
        };
        current = parent;
    }
    Err(DocumentError::new(
        ErrorCode::Cycle,
        Some(unreachable),
        format!("node {unreachable} is part of a cycle"),
    ))
}

fn validate_tree_depth(document: &Document) -> Result<(), DocumentError> {
    let mut pending = vec![(document.root(), 1)];
    while let Some((id, depth)) = pending.pop() {
        let Some(node) = document.node(id) else {
            continue;
        };
        if depth > MAX_TREE_DEPTH {
            return Err(DocumentError::new(
                ErrorCode::TreeTooDeep,
                Some(id),
                format!("the node tree must not be more than {MAX_TREE_DEPTH} levels deep"),
            ));
        }
        pending.extend(node.children().iter().map(|&child| (child, depth + 1)));
    }
    Ok(())
}

fn validate_children(document: &Document, id: Id, node: &Node) -> Result<(), DocumentError> {
    match &node.kind {
        NodeKind::Article { children, .. }
        | NodeKind::Profile { children, .. }
        | NodeKind::Section { children } => {
            let Some((&first, rest)) = children.split_first() else {
                return Err(heading_required(id));
            };
            if !matches!(kind_of(document, first), Some(NodeKind::Heading { .. })) {
                return Err(heading_required(id));
            }
            rest.iter()
                .try_for_each(|&child| validate_child(document, child, true))
        }
        NodeKind::Group { .. } | NodeKind::Unknown { .. } => node
            .children()
            .iter()
            .try_for_each(|&child| validate_child(document, child, false)),
        _ => Ok(()),
    }
}

fn validate_connector(
    document: &Document,
    id: Id,
    connector: &Connector,
) -> Result<(), DocumentError> {
    let [from, to] = connector.end_nodes();
    if from == to {
        return Err(invalid_connector(
            id,
            "connectors must connect two different nodes".to_owned(),
        ));
    }
    for end in [from, to] {
        let Some(kind) = kind_of(document, end) else {
            return Err(invalid_connector(
                id,
                format!("the connected node {end} does not exist"),
            ));
        };
        if !kind.is_placeable() && !kind.is_unknown() {
            return Err(invalid_connector(
                id,
                format!(
                    "connectors cannot be attached to {} nodes",
                    kind.type_name()
                ),
            ));
        }
    }
    Ok(())
}

fn validate_child(
    document: &Document,
    child: Id,
    allows_sections: bool,
) -> Result<(), DocumentError> {
    match kind_of(document, child) {
        Some(NodeKind::Heading { .. }) => Err(DocumentError::new(
            ErrorCode::MisplacedHeading,
            Some(child),
            "headings are only allowed as the first child of an article, profile or section",
        )),
        Some(NodeKind::Article { .. } | NodeKind::Profile { .. }) => Err(DocumentError::new(
            ErrorCode::InvalidRoot,
            Some(child),
            "only the root node may be an article or profile",
        )),
        Some(NodeKind::Section { .. }) if !allows_sections => Err(DocumentError::new(
            ErrorCode::InvalidChildren,
            Some(child),
            "sections are only allowed inside an article, profile or section",
        )),
        _ => Ok(()),
    }
}

fn validate_frames(document: &Document) -> Result<(), DocumentError> {
    let no_layouts = BTreeMap::new();
    let mut pending = vec![(document.root(), &no_layouts)];
    while let Some((id, container_layouts)) = pending.pop() {
        let Some(node) = document.node(id) else {
            continue;
        };
        validate_node_frames(id, node, container_layouts)?;
        let child_layouts = node.kind.layouts().unwrap_or(container_layouts);
        pending.extend(node.children().iter().map(|&child| (child, child_layouts)));
    }
    Ok(())
}

fn validate_node_frames(
    id: Id,
    node: &Node,
    container_layouts: &BTreeMap<Breakpoint, Layout>,
) -> Result<(), DocumentError> {
    for breakpoint in node.frames.keys() {
        let Some(layout) = container_layouts.get(breakpoint) else {
            return Err(frame_without_layout(
                id,
                format!(
                    "the layout container has no {} layout for this frame",
                    breakpoint.as_str()
                ),
            ));
        };
        if !layout.kind.places_children() {
            return Err(frame_without_layout(
                id,
                format!(
                    "the layout container arranges its children automatically in its {} layout",
                    breakpoint.as_str()
                ),
            ));
        }
    }
    if !node.kind.is_placeable() {
        return Ok(());
    }
    if let Some(breakpoint) = container_layouts
        .iter()
        .find(|(breakpoint, layout)| layout.kind.is_free() && !node.frames.contains_key(breakpoint))
        .map(|(breakpoint, _)| breakpoint)
    {
        return Err(DocumentError::new(
            ErrorCode::MissingFrame,
            Some(id),
            format!(
                "the node needs a frame for the {} layout",
                breakpoint.as_str()
            ),
        ));
    }
    Ok(())
}

fn validate_section_depth(document: &Document) -> Result<(), DocumentError> {
    let mut pending = vec![(document.root(), 0)];
    while let Some((id, depth)) = pending.pop() {
        let Some(node) = document.node(id) else {
            continue;
        };
        for &child in node.children() {
            if !matches!(kind_of(document, child), Some(NodeKind::Section { .. })) {
                continue;
            }
            if depth + 1 > MAX_SECTION_DEPTH {
                return Err(DocumentError::new(
                    ErrorCode::SectionTooDeep,
                    Some(child),
                    format!(
                        "sections must not be nested more than {MAX_SECTION_DEPTH} levels deep"
                    ),
                ));
            }
            pending.push((child, depth + 1));
        }
    }
    Ok(())
}

fn kind_of(document: &Document, id: Id) -> Option<&NodeKind> {
    document.node(id).map(|node| &node.kind)
}

fn frame_without_layout(id: Id, message: String) -> DocumentError {
    DocumentError::new(ErrorCode::FrameWithoutLayout, Some(id), message)
}

fn invalid_connector(id: Id, message: String) -> DocumentError {
    DocumentError::new(ErrorCode::InvalidConnector, Some(id), message)
}

fn heading_required(id: Id) -> DocumentError {
    DocumentError::new(
        ErrorCode::HeadingRequired,
        Some(id),
        "the first child of an article, profile or section must be a heading",
    )
}

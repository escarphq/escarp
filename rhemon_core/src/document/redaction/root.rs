// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::{Map, Value};

use crate::document::{Document, Node, NodeKind, canonical::Parts};

impl Document {
    pub fn holds_root_style(&self) -> bool {
        !self.extra().is_empty()
            || self.node(self.root()).is_some_and(|root| {
                root.style.is_some()
                    || !root.extra.is_empty()
                    || root
                        .kind
                        .layouts()
                        .into_iter()
                        .flat_map(|layouts| layouts.values())
                        .any(|layout| !layout.extra.is_empty())
            })
    }
}

pub(super) fn clear_root_style(parts: &mut Parts) {
    parts.extra.clear();
    if let Some(root) = parts.nodes.get_mut(&parts.root) {
        root.style = None;
        root.extra.clear();
        for (_, layout) in root.kind.layouts_mut().into_iter().flatten() {
            layout.extra.clear();
        }
    }
}

pub(super) fn keep_root_style_shared_with(parts: &mut Parts, head: &Document) {
    keep_shared_fields(&mut parts.extra, head.extra());
    let head_root = head.node(head.root());
    let Some(root) = parts.nodes.get_mut(&parts.root) else {
        return;
    };
    if root.style.as_ref() != head_root.and_then(|head_root| head_root.style.as_ref()) {
        root.style = None;
    }
    match head_root {
        Some(head_root) => {
            keep_shared_fields(&mut root.extra, &head_root.extra);
            let head_layouts = head_root.kind.layouts();
            for (breakpoint, layout) in root.kind.layouts_mut().into_iter().flatten() {
                match head_layouts
                    .and_then(|layouts| layouts.get(breakpoint))
                    .filter(|head_layout| head_layout.kind.mode() == layout.kind.mode())
                {
                    Some(head_layout) => keep_shared_fields(&mut layout.extra, &head_layout.extra),
                    None => layout.extra.clear(),
                }
            }
        }
        None => clear_root_style(parts),
    }
}

fn keep_shared_fields(fields: &mut Map<String, Value>, head: &Map<String, Value>) {
    fields.retain(|key, value| head.get(key) == Some(value));
}

pub(super) fn adopt_node_presentation(node: &mut Node, head_node: &Node) {
    node.style.clone_from(&head_node.style);
    node.extra.clone_from(&head_node.extra);
    for (breakpoint, frame) in &mut node.frames {
        frame.extra = head_node
            .frames
            .get(breakpoint)
            .map(|head_frame| head_frame.extra.clone())
            .unwrap_or_default();
    }
    adopt_layout_extras(&mut node.kind, &head_node.kind);
}

fn adopt_layout_extras(kind: &mut NodeKind, head_kind: &NodeKind) {
    let head_layouts = head_kind.layouts();
    for (breakpoint, layout) in kind.layouts_mut().into_iter().flatten() {
        layout.extra = head_layouts
            .and_then(|layouts| layouts.get(breakpoint))
            .filter(|head_layout| head_layout.kind.mode() == layout.kind.mode())
            .map(|head_layout| head_layout.extra.clone())
            .unwrap_or_default();
    }
}

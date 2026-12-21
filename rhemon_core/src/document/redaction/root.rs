// SPDX-License-Identifier: AGPL-3.0-only

use crate::document::{Document, canonical::Parts};

pub(super) fn holds_root_style(document: &Document) -> bool {
    !document.extra().is_empty()
        || document.node(document.root()).is_some_and(|root| {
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

pub(super) fn adopt_root_style(parts: &mut Parts, head: &Document) {
    clear_root_style(parts);
    parts.extra.clone_from(head.extra());
    if let Some(root) = parts.nodes.get_mut(&parts.root)
        && let Some(head_root) = head.node(head.root())
    {
        root.style.clone_from(&head_root.style);
        root.extra.clone_from(&head_root.extra);
        let head_layouts = head_root.kind.layouts();
        for (breakpoint, layout) in root.kind.layouts_mut().into_iter().flatten() {
            if let Some(head_layout) = head_layouts.and_then(|layouts| layouts.get(breakpoint))
                && head_layout.kind.mode() == layout.kind.mode()
            {
                layout.extra.clone_from(&head_layout.extra);
            }
        }
    }
}

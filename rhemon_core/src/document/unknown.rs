// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashSet;

use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    Block, BlockKind, Breakpoint, Document, DocumentError, ErrorCode, Id, Inline, InlineKind,
    Layout, LayoutKind, MarkKind, Node, NodeKind, Path, Source,
};

#[derive(Serialize)]
enum Fragment<'a> {
    Node {
        node_type: &'a str,
        children: Option<&'a [Id]>,
        fields: &'a Map<String, Value>,
    },
    Layout {
        breakpoint: Breakpoint,
        mode: &'a str,
        fields: &'a Map<String, Value>,
    },
    Block {
        block_type: &'a str,
        fields: &'a Map<String, Value>,
    },
    Inline {
        inline_type: &'a str,
        fields: &'a Map<String, Value>,
    },
    Mark {
        mark_type: &'a str,
        fields: &'a Map<String, Value>,
    },
    Field {
        owner: FieldOwner,
        key: &'a str,
        value: &'a Value,
    },
}

#[derive(Debug, Clone, Copy, Serialize)]
enum FieldOwner {
    Document,
    Layout(Breakpoint),
    Source,
    Node,
    Frame(Breakpoint),
    Block,
    ListItem,
    FactEntry,
    PathPoint,
    PathHandle,
    Stroke,
    Inline,
    Mark,
}

impl Document {
    pub fn check_unknown_content(&self, base: Option<&Document>) -> Result<(), DocumentError> {
        ensure_in_base(
            &document_fragments(self),
            || base.map(document_fragments).unwrap_or_default(),
            None,
        )?;
        for (&id, source) in self.sources() {
            ensure_in_base(
                &source_fragments(source),
                || {
                    base.and_then(|base| base.sources().get(&id))
                        .map(source_fragments)
                        .unwrap_or_default()
                },
                Some(id),
            )?;
        }
        for (&id, node) in self.nodes() {
            ensure_in_base(
                &node_fragments(node),
                || {
                    base.and_then(|base| base.node(id))
                        .map(node_fragments)
                        .unwrap_or_default()
                },
                Some(id),
            )?;
        }
        Ok(())
    }
}

fn ensure_in_base<'a>(
    fragments: &[Fragment<'_>],
    base_fragments: impl FnOnce() -> Vec<Fragment<'a>>,
    location: Option<Id>,
) -> Result<(), DocumentError> {
    if fragments.is_empty() {
        return Ok(());
    }
    let known: HashSet<String> = base_fragments()
        .iter()
        .filter_map(|fragment| serde_json::to_string(fragment).ok())
        .collect();
    let all_known = fragments.iter().all(|fragment| {
        serde_json::to_string(fragment).is_ok_and(|fragment| known.contains(&fragment))
    });
    if all_known {
        return Ok(());
    }
    Err(DocumentError::new(
        ErrorCode::UnknownContent,
        location,
        "unknown content is only accepted unchanged from the base revision",
    ))
}

fn document_fragments(document: &Document) -> Vec<Fragment<'_>> {
    let mut fragments = Vec::new();
    push_fields(&mut fragments, FieldOwner::Document, document.extra());
    fragments
}

fn source_fragments(source: &Source) -> Vec<Fragment<'_>> {
    let mut fragments = Vec::new();
    if let Source::Item { extra, .. } = source {
        push_fields(&mut fragments, FieldOwner::Source, extra);
    }
    fragments
}

fn node_fragments(node: &Node) -> Vec<Fragment<'_>> {
    let mut fragments = Vec::new();
    if let NodeKind::Unknown {
        node_type,
        children,
    } = &node.kind
    {
        fragments.push(Fragment::Node {
            node_type,
            children: children.as_deref(),
            fields: &node.extra,
        });
    } else {
        push_fields(&mut fragments, FieldOwner::Node, &node.extra);
    }
    for (&breakpoint, frame) in &node.frames {
        push_fields(&mut fragments, FieldOwner::Frame(breakpoint), &frame.extra);
    }
    match &node.kind {
        NodeKind::Article { layouts, .. }
        | NodeKind::Profile { layouts, .. }
        | NodeKind::Group { layouts, .. } => {
            for (&breakpoint, layout) in layouts {
                push_layout(&mut fragments, breakpoint, layout);
            }
        }
        NodeKind::Heading { content } => push_content(&mut fragments, content),
        NodeKind::Text { blocks } => {
            for block in blocks {
                push_block(&mut fragments, block);
            }
        }
        NodeKind::Figure {
            caption: Some(caption),
            ..
        } => push_content(&mut fragments, caption),
        NodeKind::Facts { entries } => {
            for entry in entries {
                push_fields(&mut fragments, FieldOwner::FactEntry, &entry.extra);
                push_content(&mut fragments, &entry.label);
                push_content(&mut fragments, &entry.value);
            }
        }
        NodeKind::Path(path) => push_path(&mut fragments, path),
        _ => {}
    }
    fragments
}

fn push_path<'a>(fragments: &mut Vec<Fragment<'a>>, path: &'a Path) {
    for point in &path.points {
        push_fields(fragments, FieldOwner::PathPoint, &point.extra);
        for handle in [&point.handle_in, &point.handle_out].into_iter().flatten() {
            push_fields(fragments, FieldOwner::PathHandle, &handle.extra);
        }
    }
    if let Some(stroke) = &path.stroke {
        push_fields(fragments, FieldOwner::Stroke, &stroke.extra);
    }
}

fn push_layout<'a>(fragments: &mut Vec<Fragment<'a>>, breakpoint: Breakpoint, layout: &'a Layout) {
    match &layout.kind {
        LayoutKind::Unknown { mode } => fragments.push(Fragment::Layout {
            breakpoint,
            mode,
            fields: &layout.extra,
        }),
        LayoutKind::Free { .. } | LayoutKind::Auto { .. } => {
            push_fields(fragments, FieldOwner::Layout(breakpoint), &layout.extra);
        }
    }
}

fn push_block<'a>(fragments: &mut Vec<Fragment<'a>>, block: &'a Block) {
    match &block.kind {
        BlockKind::Paragraph { content, .. } => {
            push_fields(fragments, FieldOwner::Block, &block.extra);
            push_content(fragments, content);
        }
        BlockKind::List { items, .. } => {
            push_fields(fragments, FieldOwner::Block, &block.extra);
            for item in items {
                push_fields(fragments, FieldOwner::ListItem, &item.extra);
                push_content(fragments, &item.content);
            }
        }
        BlockKind::Unknown { block_type } => fragments.push(Fragment::Block {
            block_type,
            fields: &block.extra,
        }),
    }
}

fn push_content<'a>(fragments: &mut Vec<Fragment<'a>>, content: &'a [Inline]) {
    for inline in content {
        if let InlineKind::Unknown { inline_type } = &inline.kind {
            fragments.push(Fragment::Inline {
                inline_type,
                fields: &inline.extra,
            });
            continue;
        }
        push_fields(fragments, FieldOwner::Inline, &inline.extra);
        let InlineKind::Text { marks, .. } = &inline.kind else {
            continue;
        };
        for mark in marks {
            if let MarkKind::Unknown { mark_type } = &mark.kind {
                fragments.push(Fragment::Mark {
                    mark_type,
                    fields: &mark.extra,
                });
            } else {
                push_fields(fragments, FieldOwner::Mark, &mark.extra);
            }
        }
    }
}

fn push_fields<'a>(
    fragments: &mut Vec<Fragment<'a>>,
    owner: FieldOwner,
    fields: &'a Map<String, Value>,
) {
    fragments.extend(
        fields
            .iter()
            .map(|(key, value)| Fragment::Field { owner, key, value }),
    );
}

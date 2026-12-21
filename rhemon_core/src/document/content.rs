// SPDX-License-Identifier: AGPL-3.0-only

use super::{Block, BlockKind, Chart, Formula, Id, Inline, Node, NodeKind};

pub(super) struct Content<'a> {
    pub(super) owner: Id,
    pub(super) list: Option<Id>,
    pub(super) inlines: &'a [Inline],
}

impl<'a> Content<'a> {
    fn new(owner: Id, inlines: &'a [Inline]) -> Self {
        Self {
            owner,
            list: None,
            inlines,
        }
    }
}

pub(super) fn contents(node_id: Id, node: &Node) -> Vec<Content<'_>> {
    match &node.kind {
        NodeKind::Heading { content } => vec![Content::new(node_id, content)],
        NodeKind::Text { blocks } => blocks.iter().flat_map(block_contents).collect(),
        NodeKind::Figure { caption, .. }
        | NodeKind::Chart(Chart { caption, .. })
        | NodeKind::Formula(Formula { caption, .. }) => {
            caption_contents(node_id, caption.as_deref()).collect()
        }
        NodeKind::Facts { entries } => entries
            .iter()
            .flat_map(|entry| {
                [
                    Content::new(entry.id, &entry.label),
                    Content::new(entry.id, &entry.value),
                ]
            })
            .collect(),
        NodeKind::Table(table) => caption_contents(node_id, table.caption.as_deref())
            .chain(
                table
                    .cells()
                    .map(|cell| Content::new(cell.id, &cell.content)),
            )
            .collect(),
        NodeKind::Article { .. }
        | NodeKind::Profile { .. }
        | NodeKind::Section { .. }
        | NodeKind::Group { .. }
        | NodeKind::Shape { .. }
        | NodeKind::Path(_)
        | NodeKind::Connector(_)
        | NodeKind::Redacted
        | NodeKind::Unknown { .. } => Vec::new(),
    }
}

fn caption_contents(node_id: Id, caption: Option<&[Inline]>) -> impl Iterator<Item = Content<'_>> {
    caption
        .into_iter()
        .map(move |caption| Content::new(node_id, caption))
}

fn block_contents(block: &Block) -> Vec<Content<'_>> {
    match &block.kind {
        BlockKind::Paragraph { id, content } => vec![Content::new(*id, content)],
        BlockKind::Quote {
            id,
            content,
            attribution,
        } => std::iter::once(content)
            .chain(attribution)
            .map(|content| Content::new(*id, content))
            .collect(),
        BlockKind::List { id, items, .. } => items
            .iter()
            .map(|item| Content {
                list: Some(*id),
                ..Content::new(item.id, &item.content)
            })
            .collect(),
        BlockKind::Unknown { .. } => Vec::new(),
    }
}

pub(super) fn contents_mut(node: &mut Node) -> Vec<&mut Vec<Inline>> {
    match &mut node.kind {
        NodeKind::Heading { content } => vec![content],
        NodeKind::Text { blocks } => blocks.iter_mut().flat_map(block_contents_mut).collect(),
        NodeKind::Figure { caption, .. }
        | NodeKind::Chart(Chart { caption, .. })
        | NodeKind::Formula(Formula { caption, .. }) => caption.iter_mut().collect(),
        NodeKind::Facts { entries } => entries
            .iter_mut()
            .flat_map(|entry| [&mut entry.label, &mut entry.value])
            .collect(),
        NodeKind::Table(table) => table
            .caption
            .iter_mut()
            .chain(
                table
                    .rows
                    .iter_mut()
                    .flat_map(|row| &mut row.cells)
                    .map(|cell| &mut cell.content),
            )
            .collect(),
        NodeKind::Article { .. }
        | NodeKind::Profile { .. }
        | NodeKind::Section { .. }
        | NodeKind::Group { .. }
        | NodeKind::Shape { .. }
        | NodeKind::Path(_)
        | NodeKind::Connector(_)
        | NodeKind::Redacted
        | NodeKind::Unknown { .. } => Vec::new(),
    }
}

fn block_contents_mut(block: &mut Block) -> Vec<&mut Vec<Inline>> {
    match &mut block.kind {
        BlockKind::Paragraph { content, .. } => vec![content],
        BlockKind::Quote {
            content,
            attribution,
            ..
        } => std::iter::once(content).chain(attribution).collect(),
        BlockKind::List { items, .. } => items.iter_mut().map(|item| &mut item.content).collect(),
        BlockKind::Unknown { .. } => Vec::new(),
    }
}

// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashSet;

use super::{Block, BlockKind, Document, Id, Inline, InlineKind, Node, NodeKind};

pub struct ReadingOrder<'a> {
    document: &'a Document,
    pending: Vec<Id>,
}

impl<'a> Iterator for ReadingOrder<'a> {
    type Item = (Id, &'a Node);

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(id) = self.pending.pop() {
            let Some(node) = self.document.node(id) else {
                continue;
            };
            if node.kind.is_presentation() {
                continue;
            }
            self.pending.extend(node.children().iter().rev());
            return Some((id, node));
        }
        None
    }
}

impl Document {
    pub fn title_text(&self) -> String {
        let heading = self
            .node(self.root())
            .and_then(|root| root.children().first())
            .and_then(|&heading| self.node(heading));
        let Some(NodeKind::Heading { content }) = heading.map(|heading| &heading.kind) else {
            return String::new();
        };
        let text: String = content
            .iter()
            .filter_map(|inline| match &inline.kind {
                InlineKind::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        text.trim().to_owned()
    }

    pub fn reading_order(&self) -> ReadingOrder<'_> {
        ReadingOrder {
            document: self,
            pending: vec![self.root()],
        }
    }

    pub fn cited_sources(&self) -> Vec<Id> {
        let citations = self
            .reading_order()
            .flat_map(|(_, node)| inline_contents(node))
            .flatten()
            .filter_map(|inline| match &inline.kind {
                InlineKind::Citation { sources, .. } => Some(sources),
                _ => None,
            });
        let mut seen = HashSet::new();
        let mut cited = Vec::new();
        for &source in citations.flatten() {
            if seen.insert(source) {
                cited.push(source);
            }
        }
        cited
    }
}

fn inline_contents(node: &Node) -> Vec<&[Inline]> {
    match &node.kind {
        NodeKind::Heading { content } => vec![content.as_slice()],
        NodeKind::Text { blocks } => blocks.iter().flat_map(block_contents).collect(),
        NodeKind::Figure { caption, .. } => caption.iter().map(Vec::as_slice).collect(),
        NodeKind::Facts { entries } => entries
            .iter()
            .flat_map(|entry| [entry.label.as_slice(), entry.value.as_slice()])
            .collect(),
        _ => Vec::new(),
    }
}

fn block_contents(block: &Block) -> Vec<&[Inline]> {
    match &block.kind {
        BlockKind::Paragraph { content, .. } => vec![content.as_slice()],
        BlockKind::List { items, .. } => items.iter().map(|item| item.content.as_slice()).collect(),
        BlockKind::Unknown { .. } => Vec::new(),
    }
}

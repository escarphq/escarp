// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashSet;

use super::{Connector, Document, Id, Inline, InlineKind, Node, NodeKind, Path, content::contents};

const MAX_SECTION_TITLE_CHARACTERS: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassageRole {
    Title,
    Heading,
    Body,
    AlternativeText,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextPassage {
    pub role: PassageRole,
    pub text: String,
}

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
        match self.title_heading().map(|(_, node)| &node.kind) {
            Some(NodeKind::Heading { content }) => plain_text(content).trim().to_owned(),
            _ => String::new(),
        }
    }

    pub fn section_title(&self, section: Id) -> String {
        let heading = self
            .node(section)
            .and_then(|node| node.children().first())
            .and_then(|heading| self.node(*heading));
        let Some(NodeKind::Heading { content }) = heading.map(|node| &node.kind) else {
            return String::new();
        };
        let title: String = text_runs(content)
            .flat_map(str::chars)
            .take(MAX_SECTION_TITLE_CHARACTERS)
            .collect();
        title.trim().to_owned()
    }

    pub fn text_passages(&self) -> Vec<TextPassage> {
        let title = self.title_heading().map(|(id, _)| id);
        let mut passages = Vec::new();
        for (id, node) in self.reading_order() {
            let heading_role = if Some(id) == title {
                PassageRole::Title
            } else {
                PassageRole::Heading
            };
            collect_passages(id, node, heading_role, &mut passages);
        }
        passages.retain(|passage| !passage.text.trim().is_empty());
        passages
    }

    fn title_heading(&self) -> Option<(Id, &Node)> {
        let &id = self.node(self.root())?.children().first()?;
        Some((id, self.node(id)?))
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
            .flat_map(|(id, node)| contents(id, node))
            .flat_map(|content| content.inlines)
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

fn collect_passages(
    id: Id,
    node: &Node,
    heading_role: PassageRole,
    passages: &mut Vec<TextPassage>,
) {
    let mut push = |role, text| passages.push(TextPassage { role, text });
    match &node.kind {
        NodeKind::Heading { content } => {
            push(heading_role, plain_text(content));
            return;
        }
        NodeKind::Facts { entries } => {
            for entry in entries {
                let label = plain_text(&entry.label);
                let value = plain_text(&entry.value);
                push(
                    PassageRole::Body,
                    format!("{}: {}", label.trim(), value.trim()),
                );
            }
            return;
        }
        NodeKind::Figure { alt, .. }
        | NodeKind::Path(Path { alt, .. })
        | NodeKind::Connector(Connector { alt, .. }) => {
            push(PassageRole::AlternativeText, alt.clone());
        }
        NodeKind::Chart(chart) => {
            push(PassageRole::Body, chart.title.clone());
            push(PassageRole::AlternativeText, chart.description.clone());
            push(PassageRole::Body, join_labels(&chart.categories));
            push(
                PassageRole::Body,
                join_labels(chart.series.iter().map(|series| &series.name)),
            );
        }
        NodeKind::Formula(formula) if formula.alt.is_empty() => {
            push(PassageRole::Body, formula.tex.clone());
        }
        NodeKind::Formula(formula) => push(PassageRole::AlternativeText, formula.alt.clone()),
        NodeKind::Text { .. }
        | NodeKind::Table(_)
        | NodeKind::Article { .. }
        | NodeKind::Profile { .. }
        | NodeKind::Section { .. }
        | NodeKind::Group { .. }
        | NodeKind::Shape { .. }
        | NodeKind::Redacted
        | NodeKind::Unknown { .. } => {}
    }
    for content in contents(id, node) {
        push(PassageRole::Body, plain_text(content.inlines));
    }
}

fn join_labels<'a>(labels: impl IntoIterator<Item = &'a String>) -> String {
    labels
        .into_iter()
        .map(|label| label.trim())
        .filter(|label| !label.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn plain_text(content: &[Inline]) -> String {
    text_runs(content).collect()
}

fn text_runs(content: &[Inline]) -> impl Iterator<Item = &str> {
    content.iter().filter_map(|inline| match &inline.kind {
        InlineKind::Text { text, .. } => Some(text.as_str()),
        InlineKind::Math { tex, alt } if alt.is_empty() => Some(tex.as_str()),
        InlineKind::Math { alt, .. } => Some(alt.as_str()),
        InlineKind::Citation { .. } | InlineKind::Redaction | InlineKind::Unknown { .. } => None,
    })
}

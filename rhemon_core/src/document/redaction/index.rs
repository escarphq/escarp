// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use super::{
    RedactError, RedactionPlan,
    elements::{citations, contents, inner_element_ids},
    plan::{Analysis, Edits, ImpliedSources},
};
use crate::document::{BlockKind, Document, Id, Inline, Node, NodeKind};

struct IndexedContent {
    owner: Id,
    list: Option<Id>,
    citations: Vec<(Id, Vec<Id>)>,
}

struct IndexedNode {
    id: Id,
    children: Vec<usize>,
    protected: bool,
    inner_ids: Vec<Id>,
    media: Option<Id>,
    cited: Vec<Id>,
    lists: Vec<Id>,
    contents: Vec<IndexedContent>,
}

pub struct RetirementIndex {
    root: Id,
    heading: Option<Id>,
    positional: BTreeSet<Id>,
    sources: BTreeSet<Id>,
    nodes: Vec<IndexedNode>,
}

impl RetirementIndex {
    pub fn new(document: &Document) -> Self {
        let mut nodes = Vec::new();
        let mut pending = vec![(document.root(), None::<usize>)];
        while let Some((id, parent)) = pending.pop() {
            let Some(node) = document.node(id) else {
                continue;
            };
            let position = nodes.len();
            nodes.push(index_node(id, node));
            if let Some(parent) = parent {
                nodes[parent].children.push(position);
            }
            pending.extend(
                node.children()
                    .iter()
                    .rev()
                    .map(|&child| (child, Some(position))),
            );
        }
        Self {
            root: document.root(),
            heading: document
                .node(document.root())
                .and_then(|root| root.children().first().copied()),
            positional: document.positional_ids(),
            sources: document.sources().keys().copied().collect(),
            nodes,
        }
    }

    pub fn heading(&self) -> Option<Id> {
        self.heading
    }

    pub fn positional_ids(&self) -> &BTreeSet<Id> {
        &self.positional
    }

    pub fn retire(&self, targets: &BTreeSet<Id>) -> Result<RedactionPlan, RedactError> {
        let analysis = self.analyze(targets, ImpliedSources::Include)?;
        Ok(RedactionPlan {
            contains_target: analysis.contains_target,
            retired: analysis.retired,
            implied_sources: analysis.implied_sources,
            media: analysis.media,
        })
    }

    pub(super) fn analyze(
        &self,
        targets: &BTreeSet<Id>,
        implied: ImpliedSources,
    ) -> Result<Analysis, RedactError> {
        if targets.contains(&self.root) {
            return Err(RedactError::RootTargeted);
        }
        let mut scan = Retirement {
            targets,
            edits: Edits::default(),
            retired: BTreeSet::new(),
            media: BTreeSet::new(),
            cited_before: BTreeSet::new(),
            cited_after: BTreeSet::new(),
        };
        let mut pending = vec![(0usize, false)];
        while let Some((position, ancestor_removed)) = pending.pop() {
            let Some(node) = self.nodes.get(position) else {
                continue;
            };
            let replaced = !ancestor_removed && targets.contains(&node.id) && !node.protected;
            if replaced {
                scan.edits.replaced_nodes.insert(node.id);
            }
            let removed = ancestor_removed || replaced;
            pending.extend(node.children.iter().map(|&child| (child, removed)));
            if removed {
                scan.remove(node);
            } else {
                scan.keep(node);
            }
        }
        let target_sources: BTreeSet<Id> = self
            .sources
            .iter()
            .filter(|source| targets.contains(source))
            .copied()
            .collect();
        let implied_sources: BTreeSet<Id> = match implied {
            ImpliedSources::Include => scan
                .cited_before
                .difference(&scan.cited_after)
                .filter(|source| !target_sources.contains(source))
                .filter(|source| self.sources.contains(source))
                .copied()
                .collect(),
            ImpliedSources::Skip => BTreeSet::new(),
        };
        let mut edits = scan.edits;
        edits.redacted_sources = target_sources.union(&implied_sources).copied().collect();
        let mut retired = scan.retired;
        retired.extend(edits.redacted_sources.iter().copied());
        Ok(Analysis {
            edits,
            contains_target: !targets.is_disjoint(&self.positional),
            retired,
            implied_sources,
            media: scan.media,
        })
    }
}

fn index_node(id: Id, node: &Node) -> IndexedNode {
    let mut lists = Vec::new();
    let mut indexed_contents = Vec::new();
    if let NodeKind::Text { blocks } = &node.kind {
        for block in blocks {
            match &block.kind {
                BlockKind::Paragraph { id, content } => indexed_contents.push(IndexedContent {
                    owner: *id,
                    list: None,
                    citations: collect_citations(content),
                }),
                BlockKind::List { id, items, .. } => {
                    lists.push(*id);
                    indexed_contents.extend(items.iter().map(|item| IndexedContent {
                        owner: item.id,
                        list: Some(*id),
                        citations: collect_citations(&item.content),
                    }));
                }
                BlockKind::Unknown { .. } => {}
            }
        }
    } else {
        indexed_contents.extend(
            contents(id, node)
                .into_iter()
                .map(|content| IndexedContent {
                    owner: content.owner,
                    list: None,
                    citations: collect_citations(content.inlines),
                }),
        );
    }
    IndexedNode {
        id,
        children: Vec::new(),
        protected: matches!(
            node.kind,
            NodeKind::Heading { .. } | NodeKind::Article { .. } | NodeKind::Profile { .. }
        ),
        inner_ids: inner_element_ids(id, node),
        media: match &node.kind {
            NodeKind::Figure { media, .. } => Some(*media),
            _ => None,
        },
        cited: contents(id, node)
            .iter()
            .flat_map(|content| citations(content.inlines).flat_map(|(_, sources)| sources))
            .copied()
            .collect(),
        lists,
        contents: indexed_contents,
    }
}

fn collect_citations(inlines: &[Inline]) -> Vec<(Id, Vec<Id>)> {
    citations(inlines)
        .map(|(id, sources)| (id, sources.to_vec()))
        .collect()
}

struct Retirement<'a> {
    targets: &'a BTreeSet<Id>,
    edits: Edits,
    retired: BTreeSet<Id>,
    media: BTreeSet<Id>,
    cited_before: BTreeSet<Id>,
    cited_after: BTreeSet<Id>,
}

impl Retirement<'_> {
    fn remove(&mut self, node: &IndexedNode) {
        self.retired.insert(node.id);
        self.retired.extend(node.inner_ids.iter().copied());
        self.media.extend(node.media);
        self.cited_before.extend(node.cited.iter().copied());
    }

    fn keep(&mut self, node: &IndexedNode) {
        for list in &node.lists {
            if self.targets.contains(list) {
                self.edits.replaced_lists.insert(*list);
                self.retired.insert(*list);
            }
        }
        for content in &node.contents {
            let removed = self.targets.contains(&content.owner)
                || content
                    .list
                    .is_some_and(|list| self.targets.contains(&list));
            if removed {
                self.edits.redacted_contents.insert(content.owner);
                self.retired.insert(content.owner);
            }
            for (citation, sources) in &content.citations {
                self.cited_before.extend(sources.iter().copied());
                if removed {
                    self.retired.insert(*citation);
                } else if self.targets.contains(citation) {
                    self.edits.replaced_citations.insert(*citation);
                    self.retired.insert(*citation);
                } else {
                    self.cited_after.extend(sources.iter().copied());
                }
            }
        }
    }
}

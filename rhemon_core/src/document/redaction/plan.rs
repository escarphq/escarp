// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use super::{
    RedactError,
    elements::{citations, inner_element_ids},
};
use crate::document::{BlockKind, Document, Id, Inline, Node, NodeKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedactionTargets {
    Elements(BTreeSet<Id>),
    Everything,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionPlan {
    pub contains_target: bool,
    pub retired: BTreeSet<Id>,
    pub implied_sources: BTreeSet<Id>,
    pub media: BTreeSet<Id>,
}

impl RedactionPlan {
    pub fn new(document: &Document, targets: &RedactionTargets) -> Result<Self, RedactError> {
        let analysis = analyze(
            document,
            &targets.resolve(document),
            ImpliedSources::Include,
        )?;
        Ok(Self {
            contains_target: analysis.contains_target,
            retired: analysis.retired,
            implied_sources: analysis.implied_sources,
            media: analysis.media,
        })
    }
}

impl RedactionTargets {
    pub(super) fn resolve(&self, document: &Document) -> BTreeSet<Id> {
        match self {
            Self::Elements(ids) => ids.clone(),
            Self::Everything => {
                let mut ids = document.positional_ids();
                ids.remove(&document.root());
                ids
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ImpliedSources {
    Include,
    Skip,
}

#[derive(Debug, Default)]
pub(super) struct Edits {
    pub(super) replaced_nodes: BTreeSet<Id>,
    pub(super) redacted_contents: BTreeSet<Id>,
    pub(super) replaced_lists: BTreeSet<Id>,
    pub(super) replaced_citations: BTreeSet<Id>,
    pub(super) redacted_sources: BTreeSet<Id>,
}

pub(super) struct Analysis {
    pub(super) edits: Edits,
    pub(super) contains_target: bool,
    pub(super) retired: BTreeSet<Id>,
    pub(super) implied_sources: BTreeSet<Id>,
    pub(super) media: BTreeSet<Id>,
}

struct Scan<'a> {
    targets: &'a BTreeSet<Id>,
    edits: Edits,
    retired: BTreeSet<Id>,
    media: BTreeSet<Id>,
    cited_before: BTreeSet<Id>,
    cited_after: BTreeSet<Id>,
}

pub(super) fn analyze(
    document: &Document,
    targets: &BTreeSet<Id>,
    implied: ImpliedSources,
) -> Result<Analysis, RedactError> {
    if targets.contains(&document.root()) {
        return Err(RedactError::RootTargeted);
    }
    let mut scan = Scan {
        targets,
        edits: Edits::default(),
        retired: BTreeSet::new(),
        media: BTreeSet::new(),
        cited_before: BTreeSet::new(),
        cited_after: BTreeSet::new(),
    };
    scan.walk_nodes(document);
    let target_sources: BTreeSet<Id> = document
        .sources()
        .keys()
        .filter(|source| targets.contains(source))
        .copied()
        .collect();
    let implied_sources = match implied {
        ImpliedSources::Include => scan
            .cited_before
            .difference(&scan.cited_after)
            .filter(|source| !target_sources.contains(source))
            .filter(|source| document.sources().contains_key(source))
            .copied()
            .collect(),
        ImpliedSources::Skip => BTreeSet::new(),
    };
    let mut edits = scan.edits;
    edits.redacted_sources = target_sources.union(&implied_sources).copied().collect();
    let mut retired = scan.retired;
    retired.extend(edits.redacted_sources.iter().copied());
    let contains_target = !targets.is_disjoint(&document.positional_ids());
    Ok(Analysis {
        edits,
        contains_target,
        retired,
        implied_sources,
        media: scan.media,
    })
}

impl Scan<'_> {
    fn walk_nodes(&mut self, document: &Document) {
        let mut pending = vec![(document.root(), false)];
        while let Some((id, ancestor_removed)) = pending.pop() {
            let Some(node) = document.node(id) else {
                continue;
            };
            let replaced = !ancestor_removed
                && self.targets.contains(&id)
                && !matches!(
                    node.kind,
                    NodeKind::Heading { .. } | NodeKind::Article { .. } | NodeKind::Profile { .. }
                );
            let removed = ancestor_removed || replaced;
            if replaced {
                self.edits.replaced_nodes.insert(id);
            }
            pending.extend(node.children().iter().map(|&child| (child, removed)));
            if removed {
                self.remove_node(id, node);
            } else {
                self.scan_kept_node(id, node);
            }
        }
    }

    fn remove_node(&mut self, id: Id, node: &Node) {
        self.retired.insert(id);
        self.retired.extend(inner_element_ids(id, node));
        if let NodeKind::Figure { media, .. } = &node.kind {
            self.media.insert(*media);
        }
        for content in super::elements::contents(id, node) {
            self.cited_before
                .extend(citations(content.inlines).flat_map(|(_, sources)| sources));
        }
    }

    fn scan_kept_node(&mut self, id: Id, node: &Node) {
        match &node.kind {
            NodeKind::Heading { content } => {
                self.scan_content(id, content, self.targets.contains(&id))
            }
            NodeKind::Text { blocks } => {
                for block in blocks {
                    match &block.kind {
                        BlockKind::Paragraph { id, content } => {
                            self.scan_content(*id, content, self.targets.contains(id));
                        }
                        BlockKind::List { id, items, .. } => {
                            let list_removed = self.targets.contains(id);
                            if list_removed {
                                self.edits.replaced_lists.insert(*id);
                                self.retired.insert(*id);
                            }
                            for item in items {
                                let removed = list_removed || self.targets.contains(&item.id);
                                self.scan_content(item.id, &item.content, removed);
                            }
                        }
                        BlockKind::Unknown { .. } => {}
                    }
                }
            }
            NodeKind::Facts { entries } => {
                for entry in entries {
                    let removed = self.targets.contains(&entry.id);
                    self.scan_content(entry.id, &entry.label, removed);
                    self.scan_content(entry.id, &entry.value, removed);
                }
            }
            NodeKind::Figure {
                caption: Some(caption),
                ..
            } => self.scan_content(id, caption, false),
            _ => {}
        }
    }

    fn scan_content(&mut self, owner: Id, inlines: &[Inline], removed: bool) {
        if removed {
            self.edits.redacted_contents.insert(owner);
            self.retired.insert(owner);
        }
        for (citation, sources) in citations(inlines) {
            self.cited_before.extend(sources);
            if removed {
                self.retired.insert(citation);
            } else if self.targets.contains(&citation) {
                self.edits.replaced_citations.insert(citation);
                self.retired.insert(citation);
            } else {
                self.cited_after.extend(sources);
            }
        }
    }
}

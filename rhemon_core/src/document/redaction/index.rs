// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeSet, HashMap};

use super::{
    RedactError, RedactionPlan,
    elements::{citations, inner_element_ids},
    plan::{Analysis, Edits, ImpliedSources, RootStyle},
    root_entries::{root_entry_ids, targeted_root_entries},
};
use crate::document::{Document, Id, Node, NodeKind, content::contents};

struct IndexedContent {
    owner: Id,
    list: Option<Id>,
    citations: Vec<(Id, Vec<Id>)>,
}

struct IndexedNode {
    id: Id,
    parent: Option<usize>,
    children: Vec<usize>,
    protected: bool,
    inner_ids: Vec<Id>,
    media: Vec<Id>,
    contents: Vec<IndexedContent>,
    connected: Option<[Id; 2]>,
}

pub struct RetirementIndex {
    root: Id,
    holds_root_style: bool,
    heading: Option<Id>,
    positional: BTreeSet<Id>,
    sources: BTreeSet<Id>,
    root_entries: BTreeSet<Id>,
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
            nodes.push(index_node(id, node, parent));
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
            holds_root_style: document.holds_root_style(),
            heading: document
                .node(document.root())
                .and_then(|root| root.children().first().copied()),
            positional: document.positional_ids(),
            sources: document.sources().keys().copied().collect(),
            root_entries: root_entry_ids(document).collect(),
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
        self.analyze(targets, ImpliedSources::Include, RootStyle::Keep)
            .map(RedactionPlan::from)
    }

    pub(super) fn analyze(
        &self,
        targets: &BTreeSet<Id>,
        implied: ImpliedSources,
        root_style: RootStyle,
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
        let mut root_media = BTreeSet::new();
        if root_style == RootStyle::Remove
            && let Some(root) = self.nodes.first()
        {
            scan.edits.removes_root_style = self.holds_root_style;
            root_media.extend(&root.media);
            scan.media.extend(&root.media);
        }
        let mut vanished = BTreeSet::new();
        let mut connectors = Vec::new();
        let mut kept = Vec::new();
        let mut edited = BTreeSet::new();
        let mut detached = Vec::new();
        let mut pending = vec![(0usize, false)];
        while let Some((position, ancestor_removed)) = pending.pop() {
            let Some(node) = self.nodes.get(position) else {
                continue;
            };
            if let Some(ends) = node.connected
                && !ancestor_removed
            {
                connectors.push((position, ends));
                continue;
            }
            if ancestor_removed {
                vanished.insert(node.id);
            }
            let replaced = !ancestor_removed && targets.contains(&node.id) && !node.protected;
            if replaced {
                scan.edits.replaced_nodes.insert(node.id);
                detached.push(position);
            }
            let removed = ancestor_removed || replaced;
            pending.extend(node.children.iter().map(|&child| (child, removed)));
            if removed {
                scan.remove(node);
            } else {
                kept.push(position);
                if scan.keep(node) {
                    edited.insert(position);
                }
            }
        }
        let positions: HashMap<Id, usize> = if connectors.is_empty() {
            HashMap::new()
        } else {
            self.nodes
                .iter()
                .enumerate()
                .map(|(position, node)| (node.id, position))
                .collect()
        };
        let mut attached_connectors = BTreeSet::new();
        for (position, ends) in connectors {
            let connector = self.nodes[position].id;
            if targets.contains(&connector) || ends.iter().any(|end| vanished.contains(end)) {
                scan.edits.removed_connectors.insert(connector);
                scan.retired.insert(connector);
                detached.push(position);
            } else if ends.iter().any(|end| {
                positions
                    .get(end)
                    .is_some_and(|&position| self.holds_retired(position, &scan.retired))
            }) {
                attached_connectors.insert(connector);
                edited.insert(position);
            }
        }
        let connected_ends = self.holders_of(&scan.retired);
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
        edits.removed_root_entries = targeted_root_entries(&self.root_entries, targets);
        let mut retired = scan.retired;
        retired.extend(edits.removed_root_entries.iter().copied());
        edits.redacted_sources = target_sources.union(&implied_sources).copied().collect();
        retired.extend(edits.redacted_sources.iter().copied());
        edited.extend(
            kept.into_iter()
                .filter(|&position| self.nodes[position].cites_any(&edits.redacted_sources)),
        );
        Ok(Analysis {
            unnamed: self.unnamed(&edited, &detached),
            edits,
            contains_target: !targets.is_disjoint(&self.positional),
            retired,
            implied_sources,
            media: scan.media,
            root_media,
            attached_connectors,
            connected_ends,
        })
    }

    pub fn holders_of(&self, ids: &BTreeSet<Id>) -> BTreeSet<Id> {
        let mut holds = vec![false; self.nodes.len()];
        for (position, node) in self.nodes.iter().enumerate().rev() {
            holds[position] = node.connected.is_none()
                && (ids.contains(&node.id)
                    || node.inner_ids.iter().any(|id| ids.contains(id))
                    || node.children.iter().any(|&child| holds[child]));
        }
        self.nodes
            .iter()
            .zip(holds)
            .filter(|(_, holds)| *holds)
            .map(|(node, _)| node.id)
            .collect()
    }

    pub fn unnamed_around(&self, removed: &BTreeSet<Id>) -> BTreeSet<Id> {
        let positions: HashMap<Id, usize> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(position, node)| (node.id, position))
            .collect();
        let holds_removed = |end: &Id| {
            positions
                .get(end)
                .is_some_and(|&position| self.holds_retired(position, removed))
        };
        let edited = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| {
                removed.contains(&node.id)
                    || node.inner_ids.iter().any(|id| removed.contains(id))
                    || node.cites_any(removed)
                    || node
                        .connected
                        .is_some_and(|ends| ends.iter().any(holds_removed))
            })
            .map(|(position, _)| position)
            .collect();
        self.unnamed(&edited, &[])
    }

    fn unnamed(&self, edited: &BTreeSet<usize>, detached: &[usize]) -> BTreeSet<Id> {
        let mut unnamed: BTreeSet<Id> = edited
            .iter()
            .map(|&position| self.nodes[position].id)
            .collect();
        let mut visited = BTreeSet::new();
        for &position in edited.iter().chain(detached) {
            let mut current = self.nodes[position].parent;
            while let Some(ancestor) = current {
                if !visited.insert(ancestor) {
                    break;
                }
                unnamed.insert(self.nodes[ancestor].id);
                current = self.nodes[ancestor].parent;
            }
        }
        unnamed.remove(&self.root);
        unnamed
    }

    fn holds_retired(&self, root: usize, retired: &BTreeSet<Id>) -> bool {
        let mut pending = vec![root];
        while let Some(position) = pending.pop() {
            let Some(node) = self.nodes.get(position) else {
                continue;
            };
            if retired.contains(&node.id) || node.inner_ids.iter().any(|id| retired.contains(id)) {
                return true;
            }
            pending.extend(&node.children);
        }
        false
    }
}

impl IndexedNode {
    fn cites_any(&self, sources: &BTreeSet<Id>) -> bool {
        self.contents
            .iter()
            .flat_map(|content| &content.citations)
            .flat_map(|(_, cited)| cited)
            .any(|source| sources.contains(source))
    }
}

fn index_node(id: Id, node: &Node, parent: Option<usize>) -> IndexedNode {
    IndexedNode {
        id,
        parent,
        children: Vec::new(),
        protected: matches!(
            node.kind,
            NodeKind::Heading { .. } | NodeKind::Article { .. } | NodeKind::Profile { .. }
        ),
        inner_ids: inner_element_ids(id, node),
        media: node.media_references(),
        contents: contents(id, node)
            .into_iter()
            .map(|content| IndexedContent {
                owner: content.owner,
                list: content.list,
                citations: citations(content.inlines)
                    .map(|(id, sources)| (id, sources.to_vec()))
                    .collect(),
            })
            .collect(),
        connected: match &node.kind {
            NodeKind::Connector(connector) => Some(connector.end_nodes()),
            _ => None,
        },
    }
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
        self.media.extend(&node.media);
        self.cited_before.extend(
            node.contents
                .iter()
                .flat_map(|content| &content.citations)
                .flat_map(|(_, sources)| sources),
        );
    }

    fn keep(&mut self, node: &IndexedNode) -> bool {
        let mut edited = false;
        for content in &node.contents {
            let replaced_list = content.list.filter(|list| self.targets.contains(list));
            self.edits.replaced_lists.extend(replaced_list);
            self.retired.extend(replaced_list);
            let removed = replaced_list.is_some() || self.targets.contains(&content.owner);
            if removed {
                self.edits.redacted_contents.insert(content.owner);
                self.retired.insert(content.owner);
                edited = true;
            }
            if removed && content.owner == node.id {
                self.media.extend(&node.media);
            }
            for (citation, sources) in &content.citations {
                self.cited_before.extend(sources.iter().copied());
                if removed {
                    self.retired.insert(*citation);
                } else if self.targets.contains(citation) {
                    self.edits.replaced_citations.insert(*citation);
                    self.retired.insert(*citation);
                    edited = true;
                } else {
                    self.cited_after.extend(sources.iter().copied());
                }
            }
        }
        edited
    }
}

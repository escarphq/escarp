// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::elements::{citations, inner_element_ids};
use crate::document::{Document, Id, Node, canonical::Parts, content::contents};

pub(super) fn clear_names(nodes: &mut BTreeMap<Id, Node>, unnamed: &BTreeSet<Id>) {
    for id in unnamed {
        if let Some(node) = nodes.get_mut(id) {
            node.name = None;
        }
    }
}

pub(super) fn clear_all_names(nodes: &mut BTreeMap<Id, Node>) {
    for node in nodes.values_mut() {
        node.name = None;
    }
}

pub(super) fn nodes_holding(nodes: &BTreeMap<Id, Node>, ids: &HashSet<Id>) -> BTreeSet<Id> {
    nodes
        .iter()
        .filter(|(id, node)| {
            ids.contains(id)
                || inner_element_ids(**id, node)
                    .iter()
                    .any(|inner| ids.contains(inner))
                || contents(**id, node).iter().any(|content| {
                    citations(content.inlines)
                        .flat_map(|(_, sources)| sources)
                        .any(|source| ids.contains(source))
                })
        })
        .map(|(&id, _)| id)
        .collect()
}

pub(super) fn clear_names_around(parts: &mut Parts, changed: &BTreeSet<Id>) {
    let parents: HashMap<Id, Id> = parts
        .nodes
        .iter()
        .flat_map(|(&parent, node)| node.children().iter().map(move |&child| (child, parent)))
        .collect();
    let mut unnamed = BTreeSet::new();
    for &id in changed {
        let mut current = Some(id);
        while let Some(node) = current {
            if node == parts.root || !unnamed.insert(node) {
                break;
            }
            current = parents.get(&node).copied();
        }
    }
    clear_names(&mut parts.nodes, &unnamed);
}

impl Document {
    pub fn clear_names(&mut self, unnamed: &BTreeSet<Id>) {
        clear_names(self.nodes_mut(), unnamed);
    }
}

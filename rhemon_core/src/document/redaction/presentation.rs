// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use crate::document::{Document, Id, Node, NodeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClearedField {
    Name,
    Description,
}

impl ClearedField {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Description => "description",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "name" => Some(Self::Name),
            "description" => Some(Self::Description),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClearedPresentation {
    fields: BTreeSet<(Id, ClearedField)>,
}

impl ClearedPresentation {
    pub fn add_names<'a>(&mut self, ids: impl IntoIterator<Item = &'a Id>) {
        self.fields
            .extend(ids.into_iter().map(|&id| (id, ClearedField::Name)));
    }

    pub(super) fn add_descriptions<'a>(&mut self, ids: impl IntoIterator<Item = &'a Id>) {
        self.fields
            .extend(ids.into_iter().map(|&id| (id, ClearedField::Description)));
    }

    pub fn extend(&mut self, other: Self) {
        self.fields.extend(other.fields);
    }

    pub fn fields(&self) -> &BTreeSet<(Id, ClearedField)> {
        &self.fields
    }

    pub fn outside(&self, retired: &BTreeSet<Id>) -> BTreeSet<(Id, ClearedField)> {
        self.fields
            .iter()
            .filter(|(id, _)| !retired.contains(id))
            .copied()
            .collect()
    }
}

impl Document {
    pub fn held_presentation(&self) -> BTreeSet<(Id, ClearedField)> {
        let mut held = BTreeSet::new();
        for (&id, node) in self.nodes() {
            if node.name.is_some() {
                held.insert((id, ClearedField::Name));
            }
            if holds_description(node) {
                held.insert((id, ClearedField::Description));
            }
        }
        held
    }

    pub fn reintroduces_presentation(
        &self,
        head: Option<&Document>,
        cleared: &BTreeSet<(Id, ClearedField)>,
    ) -> bool {
        cleared.iter().any(|&(id, field)| {
            let Some(node) = self.node(id) else {
                return false;
            };
            let current = head.and_then(|head| head.node(id));
            match field {
                ClearedField::Name => {
                    node.name.is_some() && current.is_none_or(|current| current.name != node.name)
                }
                ClearedField::Description => {
                    holds_description(node)
                        && current.is_none_or(|current| !describes_alike(node, current))
                }
            }
        })
    }
}

fn holds_description(node: &Node) -> bool {
    let NodeKind::Connector(connector) = &node.kind else {
        return false;
    };
    !connector.alt.is_empty()
        || !connector.from.extra.is_empty()
        || !connector.to.extra.is_empty()
        || !connector.stroke.extra.is_empty()
        || !node.extra.is_empty()
}

fn describes_alike(node: &Node, other: &Node) -> bool {
    match (&node.kind, &other.kind) {
        (NodeKind::Connector(connector), NodeKind::Connector(other_connector)) => {
            connector.describes_like(other_connector) && node.extra == other.extra
        }
        _ => false,
    }
}

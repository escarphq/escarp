// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    Aspect, ChangeAction, ChangeId, ChangeTarget, Difference, DocumentComparison,
    view::{
        DocumentView, Fields, aspect_fields, aspect_of, collect_cited_sources, count_redactions,
        has_equal_aspect, node_type,
    },
};
use crate::document::{
    CURRENT_SCHEMA_VERSION, Document, DocumentError, Id, Source, ValidationLevel,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictReason {
    ChangedSince,
    MissingElement,
    MissingParent,
    DependentChange,
    Redacted,
    InvalidResult,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevertStatus {
    Applicable,
    Unchanged,
    Conflict(ConflictReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangeOutcome {
    pub id: ChangeId,
    pub status: RevertStatus,
}

#[derive(Debug)]
pub struct Revert {
    pub outcomes: Vec<ChangeOutcome>,
    pub document: Option<Document>,
}

impl Revert {
    pub fn has_conflicts(&self) -> bool {
        self.outcomes
            .iter()
            .any(|outcome| matches!(outcome.status, RevertStatus::Conflict(_)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the compared revisions do not contain the change {0}")]
pub struct UnknownChange(pub ChangeId);

pub fn revert_changes(
    head: &Document,
    from: &Document,
    to: &Document,
    selected: Option<&BTreeSet<ChangeId>>,
) -> Result<Revert, UnknownChange> {
    let comparison = DocumentComparison::new(Some(from), to);
    let differences = comparison.find_differences();
    if let Some(selected) = selected {
        let known: HashSet<ChangeId> = differences.iter().map(|change| change.id).collect();
        if let Some(id) = selected.iter().find(|id| !known.contains(id)) {
            return Err(UnknownChange(*id));
        }
    }
    let selected: Vec<Difference> = differences
        .into_iter()
        .filter(|change| selected.is_none_or(|selected| selected.contains(&change.id)))
        .collect();
    Ok(Reversal::new(&comparison, from, head).run(&selected))
}

struct Reversal<'a> {
    comparison: &'a DocumentComparison<'a>,
    from_document: &'a Document,
    head_document: &'a Document,
    head: DocumentView,
    result: DocumentView,
    sources: BTreeMap<Id, Source>,
    extra: Map<String, Value>,
    statuses: HashMap<ChangeId, RevertStatus>,
}

impl<'a> Reversal<'a> {
    fn new(comparison: &'a DocumentComparison<'a>, from: &'a Document, head: &'a Document) -> Self {
        Self {
            comparison,
            from_document: from,
            head_document: head,
            head: DocumentView::new(head),
            result: DocumentView::new(head),
            sources: head.sources().clone(),
            extra: head.extra().clone(),
            statuses: HashMap::new(),
        }
    }

    fn run(mut self, selected: &[Difference]) -> Revert {
        for change in selected {
            let status = self.assess(*change);
            self.statuses.insert(change.id, status);
        }
        self.apply_fields(selected);
        self.apply_placements(selected);
        self.apply_removals(selected);
        self.drop_children_of_leaves(selected);
        self.apply_sources(selected);
        let document = self.build(selected);

        let revert = Revert {
            outcomes: selected
                .iter()
                .map(|change| ChangeOutcome {
                    id: change.id,
                    status: self.status(change.id),
                })
                .collect(),
            document,
        };
        if revert.has_conflicts() {
            return Revert {
                document: None,
                ..revert
            };
        }
        revert
    }

    fn status(&self, id: ChangeId) -> RevertStatus {
        self.statuses
            .get(&id)
            .copied()
            .unwrap_or(RevertStatus::Unchanged)
    }

    fn is_applicable(&self, id: ChangeId) -> bool {
        self.status(id) == RevertStatus::Applicable
    }

    fn reject(&mut self, id: ChangeId, reason: ConflictReason) {
        self.statuses.insert(id, RevertStatus::Conflict(reason));
    }

    fn assess(&self, change: Difference) -> RevertStatus {
        match (change.id.target(), change.id.aspect()) {
            (ChangeTarget::Node(id), Aspect::Node) => self.assess_whole_node(id, change.action),
            (ChangeTarget::Node(id), Aspect::Structure) => self.assess_placement(id),
            (ChangeTarget::Node(id), aspect) => self.assess_fields(id, aspect),
            (ChangeTarget::Source(id), _) => self.assess_source(id),
            (ChangeTarget::Document, _) => assess_value(
                Some(self.head_document.extra()),
                Some(self.from_document.extra()),
                Some(self.comparison.to_document.extra()),
            ),
        }
    }

    fn assess_source(&self, id: Id) -> RevertStatus {
        let head = self.head_document.sources().get(&id);
        let from = self.from_document.sources().get(&id);
        let status = assess_value(head, from, self.comparison.to_document.sources().get(&id));
        let is_redacted = |source: Option<&Source>| matches!(source, Some(Source::Redacted));
        let is_affected = match status {
            RevertStatus::Applicable => is_redacted(from),
            RevertStatus::Unchanged => false,
            RevertStatus::Conflict(_) => is_redacted(head),
        };
        if is_affected {
            RevertStatus::Conflict(ConflictReason::Redacted)
        } else {
            status
        }
    }

    fn assess_whole_node(&self, id: Id, action: ChangeAction) -> RevertStatus {
        let head = self.head.nodes.get(&id);
        let from = self.comparison.from.nodes.get(&id);
        let to = self.comparison.to.nodes.get(&id);
        let status = assess_value(head, from, to);
        let was_moved = action == ChangeAction::Added
            && self.head.parent_of(id) != self.comparison.to.parent_of(id);
        match status {
            RevertStatus::Conflict(_) if head.is_some_and(is_redacted) => {
                RevertStatus::Conflict(ConflictReason::Redacted)
            }
            RevertStatus::Applicable if was_moved => {
                RevertStatus::Conflict(ConflictReason::ChangedSince)
            }
            RevertStatus::Applicable if from.is_some_and(|from| adds_redaction(from, head)) => {
                RevertStatus::Conflict(ConflictReason::Redacted)
            }
            status => status,
        }
    }

    fn assess_placement(&self, id: Id) -> RevertStatus {
        if !self.head.nodes.contains_key(&id) {
            RevertStatus::Conflict(ConflictReason::MissingElement)
        } else if self.head.has_same_placement(&self.comparison.to, id) {
            RevertStatus::Applicable
        } else if self.head.has_same_placement(&self.comparison.from, id) {
            RevertStatus::Unchanged
        } else {
            RevertStatus::Conflict(ConflictReason::ChangedSince)
        }
    }

    fn assess_fields(&self, id: Id, aspect: Aspect) -> RevertStatus {
        let (Some(head), Some(from), Some(to)) = (
            self.head.nodes.get(&id),
            self.comparison.from.nodes.get(&id),
            self.comparison.to.nodes.get(&id),
        ) else {
            return RevertStatus::Conflict(ConflictReason::MissingElement);
        };
        if is_redacted(head) && !is_redacted(to) {
            RevertStatus::Conflict(ConflictReason::Redacted)
        } else if node_type(head) != node_type(to) {
            RevertStatus::Conflict(ConflictReason::ChangedSince)
        } else if has_equal_aspect(head, to, aspect) {
            if adds_redaction(&aspect_fields(from, aspect), Some(head)) {
                return RevertStatus::Conflict(ConflictReason::Redacted);
            }
            RevertStatus::Applicable
        } else if has_equal_aspect(head, from, aspect) {
            RevertStatus::Unchanged
        } else {
            RevertStatus::Conflict(ConflictReason::ChangedSince)
        }
    }

    fn apply_fields(&mut self, selected: &[Difference]) {
        for change in selected {
            let ChangeTarget::Node(id) = change.id.target() else {
                continue;
            };
            if change.action != ChangeAction::Changed || !self.is_applicable(change.id) {
                continue;
            }
            let (Some(from), Some(node)) = (
                self.comparison.from.nodes.get(&id),
                self.result.nodes.get_mut(&id),
            ) else {
                continue;
            };
            if change.id.aspect() == Aspect::Node {
                *node = from.clone();
                if self.comparison.from.children.contains_key(&id) {
                    self.result.children.entry(id).or_default();
                }
            } else {
                replace_aspect(node, from, change.id.aspect());
            }
        }
    }

    fn apply_placements(&mut self, selected: &[Difference]) {
        let mut placements = HashMap::new();
        for change in selected {
            let ChangeTarget::Node(id) = change.id.target() else {
                continue;
            };
            let places_node = matches!(change.action, ChangeAction::Moved | ChangeAction::Removed);
            if places_node && self.is_applicable(change.id) {
                placements.insert(id, change.id);
                self.result.detach(id);
            }
        }
        for id in &self.comparison.from.order {
            let Some(change) = placements.get(id) else {
                continue;
            };
            if let Err(reason) = self.place(*id, *change) {
                self.reject(*change, reason);
                self.put_back(*id);
            }
        }
    }

    fn put_back(&mut self, id: Id) {
        let Some(parent) = self.head.parent_of(id) else {
            return;
        };
        if !self.result.is_within(parent, id) {
            let previous_sibling = self
                .result
                .last_child_among(parent, self.head.siblings_before(id));
            self.result.attach(id, parent, previous_sibling);
        }
    }

    fn place(&mut self, id: Id, change: ChangeId) -> Result<(), ConflictReason> {
        let from = &self.comparison.from;
        let Some(parent) = from.parent_of(id) else {
            return Err(ConflictReason::InvalidResult);
        };
        if !self.result.nodes.contains_key(&parent) {
            let removed_with_parent = !self.comparison.to.nodes.contains_key(&parent);
            return Err(if removed_with_parent {
                ConflictReason::DependentChange
            } else {
                ConflictReason::MissingParent
            });
        }
        if self.result.is_within(parent, id) {
            return Err(ConflictReason::ChangedSince);
        }
        if change.aspect() == Aspect::Node
            && let Some(fields) = from.nodes.get(&id)
        {
            self.result.nodes.insert(id, fields.clone());
            if from.children.contains_key(&id) {
                self.result.children.insert(id, Vec::new());
            }
        }
        let previous_sibling = self
            .result
            .last_child_among(parent, from.siblings_before(id));
        self.result.attach(id, parent, previous_sibling);
        Ok(())
    }

    fn apply_removals(&mut self, selected: &[Difference]) {
        let removals: HashSet<Id> = selected
            .iter()
            .filter(|change| change.action == ChangeAction::Added && self.is_applicable(change.id))
            .filter_map(|change| match change.id.target() {
                ChangeTarget::Node(id) => Some(id),
                _ => None,
            })
            .collect();
        let connected = self.find_connected_nodes(&removals);
        for id in self.comparison.to.order.iter().rev() {
            if !removals.contains(id) {
                continue;
            }
            if connected.contains(id) {
                self.reject(
                    ChangeId::node(*id, Aspect::Node),
                    ConflictReason::DependentChange,
                );
                continue;
            }
            let Some(child) = self.result.children_of(*id).first() else {
                self.result.remove(*id);
                continue;
            };
            let reason = if self.comparison.to.nodes.contains_key(child) {
                ConflictReason::DependentChange
            } else {
                ConflictReason::ChangedSince
            };
            self.reject(ChangeId::node(*id, Aspect::Node), reason);
        }
    }

    fn find_connected_nodes(&self, removals: &HashSet<Id>) -> HashSet<Id> {
        self.result
            .nodes
            .iter()
            .filter(|(id, _)| !removals.contains(id))
            .flat_map(|(_, fields)| connector_ends(fields))
            .collect()
    }

    fn drop_children_of_leaves(&mut self, selected: &[Difference]) {
        for change in selected {
            if let ChangeTarget::Node(id) = change.id.target()
                && change.id.aspect() == Aspect::Node
                && change.action == ChangeAction::Changed
                && self.is_applicable(change.id)
                && !self.comparison.from.children.contains_key(&id)
                && self.result.children_of(id).is_empty()
            {
                self.result.children.remove(&id);
            }
        }
    }

    fn find_cited_sources(&self) -> HashSet<Id> {
        let mut cited = HashSet::new();
        for fields in self.result.nodes.values() {
            collect_cited_sources(fields, &mut cited);
        }
        cited.into_iter().filter_map(|id| id.parse().ok()).collect()
    }

    fn apply_sources(&mut self, selected: &[Difference]) {
        let cited = self.find_cited_sources();
        for change in selected {
            if !self.is_applicable(change.id) {
                continue;
            }
            match change.id.target() {
                ChangeTarget::Source(id) => {
                    if let Some(source) = self.from_document.sources().get(&id) {
                        self.sources.insert(id, source.clone());
                    } else if cited.contains(&id) {
                        self.reject(change.id, ConflictReason::DependentChange);
                    } else {
                        self.sources.remove(&id);
                    }
                }
                ChangeTarget::Document => self.extra = self.from_document.extra().clone(),
                ChangeTarget::Node(_) => {}
            }
        }
    }

    fn build(&mut self, selected: &[Difference]) -> Option<Document> {
        let applied: Vec<ChangeId> = selected
            .iter()
            .map(|change| change.id)
            .filter(|id| self.is_applicable(*id))
            .collect();
        if applied.is_empty() {
            return None;
        }
        match self.validate() {
            Ok(document) if document == *self.head_document => {
                self.statuses
                    .extend(applied.iter().map(|id| (*id, RevertStatus::Unchanged)));
                None
            }
            Ok(document) => Some(document),
            Err(error) => {
                self.reject_invalid(&applied, error.location());
                None
            }
        }
    }

    fn validate(&self) -> Result<Document, DocumentError> {
        let nodes: Map<String, Value> = self
            .result
            .nodes
            .iter()
            .map(|(id, fields)| {
                let mut fields = fields.clone();
                if let Some(children) = self.result.children.get(id) {
                    let children: Value = children.iter().map(ToString::to_string).collect();
                    fields.insert("children".to_owned(), children);
                }
                (id.to_string(), Value::Object(fields))
            })
            .collect();
        let sources: Map<String, Value> = self
            .sources
            .iter()
            .filter_map(|(id, source)| Some((id.to_string(), serde_json::to_value(source).ok()?)))
            .collect();
        let mut document = self.extra.clone();
        document.insert("schema".to_owned(), CURRENT_SCHEMA_VERSION.into());
        document.insert("root".to_owned(), self.head.root.to_string().into());
        document.insert("nodes".to_owned(), Value::Object(nodes));
        document.insert("sources".to_owned(), Value::Object(sources));
        Document::from_value_with(
            Value::Object(document),
            self.head_document.kind(),
            ValidationLevel::Publication,
        )
        .map(|validated| validated.document)
    }

    fn reject_invalid(&mut self, applied: &[ChangeId], location: Option<Id>) {
        let located: HashSet<ChangeId> = applied
            .iter()
            .copied()
            .filter(|id| match id.target() {
                ChangeTarget::Node(target) => {
                    Some(target) == location
                        || location.is_some_and(|parent| {
                            self.comparison.from.parent_of(target) == Some(parent)
                                || self.comparison.to.parent_of(target) == Some(parent)
                        })
                }
                ChangeTarget::Source(target) => Some(target) == location,
                ChangeTarget::Document => false,
            })
            .collect();
        for id in applied {
            if located.is_empty() || located.contains(id) {
                self.reject(*id, ConflictReason::InvalidResult);
            }
        }
    }
}

fn assess_value<T: PartialEq>(head: Option<&T>, from: Option<&T>, to: Option<&T>) -> RevertStatus {
    if head == to {
        RevertStatus::Applicable
    } else if head == from {
        RevertStatus::Unchanged
    } else if head.is_none() {
        RevertStatus::Conflict(ConflictReason::MissingElement)
    } else {
        RevertStatus::Conflict(ConflictReason::ChangedSince)
    }
}

fn adds_redaction(from: &Fields, head: Option<&Fields>) -> bool {
    let mut returning = HashMap::new();
    count_redactions(from, &mut returning);
    if returning.is_empty() {
        return false;
    }
    let mut present = HashMap::new();
    if let Some(head) = head {
        count_redactions(head, &mut present);
    }
    returning
        .iter()
        .any(|(placeholder, count)| present.get(placeholder).copied().unwrap_or(0) < *count)
}

fn connector_ends(fields: &Fields) -> Vec<Id> {
    if node_type(fields) != "connector" {
        return Vec::new();
    }
    ["from", "to"]
        .into_iter()
        .filter_map(|end| fields.get(end)?.get("node")?.as_str()?.parse().ok())
        .collect()
}

fn is_redacted(fields: &Fields) -> bool {
    node_type(fields) == "redacted"
}

fn replace_aspect(node: &mut Fields, from: &Fields, aspect: Aspect) {
    let node_type = node_type(node).to_owned();
    node.retain(|field, _| field == "type" || aspect_of(&node_type, field) != aspect);
    node.extend(aspect_fields(from, aspect));
}

// SPDX-License-Identifier: AGPL-3.0-only

mod change_id;
mod revert;
mod text;
mod view;

use std::collections::{HashMap, HashSet};

use serde::{Serialize, Serializer};
use serde_json::{Value, json};

pub use change_id::{Aspect, ChangeId, ChangeIdError, ChangeTarget};
pub use revert::{
    ChangeOutcome, ConflictReason, Revert, RevertStatus, UnknownChange, revert_changes,
};
pub use text::{SegmentContent, TextOperation, TextSegment};

use self::{
    text::TextComparison,
    view::{DocumentView, aspect_fragment, find_moved_nodes, has_equal_aspect, node_type},
};
use super::{Document, Id, Source};

const TEXT_COMPARISON_EFFORT: usize = 20_000_000;
const FIELD_ASPECTS: [Aspect; 3] = [Aspect::Content, Aspect::Presentation, Aspect::Unknown];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComparisonLimits {
    pub changes: usize,
    pub bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeAction {
    Added,
    Removed,
    Changed,
    Moved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SectionReference {
    pub node_id: Id,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    #[serde(serialize_with = "serialize_change_id")]
    pub id: ChangeId,
    pub action: ChangeAction,
    pub node_type: Option<String>,
    pub section: Option<SectionReference>,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub text: Option<Vec<TextSegment>>,
    pub truncated: bool,
}

impl Change {
    fn drop_contents(&mut self) {
        self.before = None;
        self.after = None;
        self.text = None;
        self.truncated = true;
    }
}

fn serialize_change_id<S: Serializer>(id: &ChangeId, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(id)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Comparison {
    pub changes: Vec<Change>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Difference {
    id: ChangeId,
    action: ChangeAction,
}

pub fn compare_documents(
    from: Option<&Document>,
    to: &Document,
    limits: ComparisonLimits,
) -> Comparison {
    let comparison = DocumentComparison::new(from, to);
    let mut text = TextComparison::new(TEXT_COMPARISON_EFFORT);
    let mut remaining_bytes = limits.bytes;
    let mut differences = comparison.find_differences().into_iter();
    let mut changes: Vec<Change> = Vec::new();
    for difference in differences.by_ref().take(limits.changes) {
        let mut change = comparison.describe(difference, &mut text);
        match remaining_bytes.checked_sub(measure(&change)) {
            Some(remaining) => remaining_bytes = remaining,
            None => change.drop_contents(),
        }
        changes.push(change);
    }
    let truncated = differences.next().is_some();
    Comparison { changes, truncated }
}

fn measure(change: &Change) -> usize {
    serde_json::to_vec(change).map_or(usize::MAX, |json| json.len())
}

struct DocumentComparison<'a> {
    from_document: Option<&'a Document>,
    to_document: &'a Document,
    from: DocumentView,
    to: DocumentView,
}

impl<'a> DocumentComparison<'a> {
    fn new(from: Option<&'a Document>, to: &'a Document) -> Self {
        Self {
            from_document: from,
            to_document: to,
            from: from.map_or_else(|| DocumentView::empty(to.root()), DocumentView::new),
            to: DocumentView::new(to),
        }
    }

    fn find_differences(&self) -> Vec<Difference> {
        let moved = find_moved_nodes(&self.from, &self.to);
        let mut differences = Vec::new();
        for id in self.merge_reading_orders() {
            self.find_node_differences(id, &moved, &mut differences);
        }
        self.find_source_differences(&mut differences);
        if self
            .from_document
            .is_some_and(|from| from.extra() != self.to_document.extra())
        {
            differences.push(Difference {
                id: ChangeId::document(),
                action: ChangeAction::Changed,
            });
        }
        differences
    }

    fn merge_reading_orders(&self) -> Vec<Id> {
        let mut removed_after: HashMap<Option<Id>, Vec<Id>> = HashMap::new();
        let mut anchor = None;
        for id in &self.from.order {
            if self.to.nodes.contains_key(id) {
                anchor = Some(*id);
            } else {
                removed_after.entry(anchor).or_default().push(*id);
            }
        }
        let mut order = removed_after.remove(&None).unwrap_or_default();
        for id in &self.to.order {
            order.push(*id);
            order.extend(removed_after.remove(&Some(*id)).unwrap_or_default());
        }
        order
    }

    fn find_node_differences(
        &self,
        id: Id,
        moved: &HashSet<Id>,
        differences: &mut Vec<Difference>,
    ) {
        let mut push = |aspect, action| {
            differences.push(Difference {
                id: ChangeId::node(id, aspect),
                action,
            });
        };
        let (from, to) = match (self.from.nodes.get(&id), self.to.nodes.get(&id)) {
            (Some(from), Some(to)) => (from, to),
            (None, _) => return push(Aspect::Node, ChangeAction::Added),
            (Some(_), None) => return push(Aspect::Node, ChangeAction::Removed),
        };
        if moved.contains(&id) {
            push(Aspect::Structure, ChangeAction::Moved);
        }
        if node_type(from) != node_type(to) {
            return push(Aspect::Node, ChangeAction::Changed);
        }
        for aspect in FIELD_ASPECTS {
            if !has_equal_aspect(from, to, aspect) {
                push(aspect, ChangeAction::Changed);
            }
        }
    }

    fn find_source_differences(&self, differences: &mut Vec<Difference>) {
        let to = self.to_document.sources();
        let mut push = |id, action| {
            differences.push(Difference {
                id: ChangeId::source(id),
                action,
            });
        };
        for (id, source) in to {
            match self.find_previous_source(*id) {
                None => push(*id, ChangeAction::Added),
                Some(previous) if previous != source => push(*id, ChangeAction::Changed),
                Some(_) => {}
            }
        }
        for id in self
            .from_document
            .iter()
            .flat_map(|from| from.sources().keys())
        {
            if !to.contains_key(id) {
                push(*id, ChangeAction::Removed);
            }
        }
    }

    fn find_previous_source(&self, id: Id) -> Option<&Source> {
        self.from_document.and_then(|from| from.sources().get(&id))
    }

    fn describe(&self, difference: Difference, text: &mut TextComparison) -> Change {
        let Difference { id, action } = difference;
        let mut change = Change {
            id,
            action,
            node_type: None,
            section: None,
            before: None,
            after: None,
            text: None,
            truncated: false,
        };
        match id.target() {
            ChangeTarget::Node(node) => {
                self.describe_node(node, id.aspect(), &mut change, text);
            }
            ChangeTarget::Source(source) => {
                change.before = to_json(self.find_previous_source(source));
                change.after = to_json(self.to_document.sources().get(&source));
            }
            ChangeTarget::Document => {
                change.before = to_json(self.from_document.map(Document::extra));
                change.after = to_json(Some(self.to_document.extra()));
            }
        }
        change
    }

    fn describe_node(
        &self,
        id: Id,
        aspect: Aspect,
        change: &mut Change,
        text: &mut TextComparison,
    ) {
        let from = self.from.nodes.get(&id);
        let to = self.to.nodes.get(&id);
        change.node_type = to.or(from).map(|fields| node_type(fields).to_owned());
        change.section = if to.is_some() {
            find_section(self.to_document, &self.to, id)
        } else {
            self.from_document
                .and_then(|document| find_section(document, &self.from, id))
        };
        match aspect {
            Aspect::Structure => {
                change.before = Some(describe_placement(&self.from, id));
                change.after = Some(describe_placement(&self.to, id));
            }
            Aspect::Node => {
                change.before = from.map(|fields| Value::Object(fields.clone()));
                change.after = to.map(|fields| Value::Object(fields.clone()));
            }
            _ => {
                change.before = from.map(|fields| aspect_fragment(fields, aspect));
                change.after = to.map(|fields| aspect_fragment(fields, aspect));
            }
        }
        if let (Aspect::Content, Some(from), Some(to)) = (aspect, from, to) {
            change.text = text.compare(from, to);
        }
    }
}

fn to_json(value: Option<&impl Serialize>) -> Option<Value> {
    value.and_then(|value| serde_json::to_value(value).ok())
}

fn describe_placement(view: &DocumentView, id: Id) -> Value {
    json!({
        "parent_id": view.parent_of(id),
        "previous_sibling_id": view.siblings_before(id).last(),
    })
}

fn find_section(document: &Document, view: &DocumentView, id: Id) -> Option<SectionReference> {
    let mut current = view.parent_of(id);
    while let Some(parent) = current {
        if view.nodes.get(&parent).map(node_type) == Some("section") {
            return Some(SectionReference {
                node_id: parent,
                title: document.section_title(parent),
            });
        }
        current = view.parent_of(parent);
    }
    None
}

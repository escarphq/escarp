// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Map, Value};

use super::Aspect;
use crate::document::{Document, Id, Node, NodeKind};

const TYPE_FIELD: &str = "type";
const CHILDREN_FIELD: &str = "children";

pub(super) type Fields = Map<String, Value>;

pub(super) struct DocumentView {
    pub(super) root: Id,
    pub(super) nodes: BTreeMap<Id, Fields>,
    pub(super) children: HashMap<Id, Vec<Id>>,
    pub(super) parents: HashMap<Id, Id>,
    pub(super) order: Vec<Id>,
}

impl DocumentView {
    pub(super) fn empty(root: Id) -> Self {
        Self {
            root,
            nodes: BTreeMap::new(),
            children: HashMap::new(),
            parents: HashMap::new(),
            order: Vec::new(),
        }
    }

    pub(super) fn new(document: &Document) -> Self {
        let mut view = Self::empty(document.root());
        for (id, node) in document.nodes() {
            view.nodes.insert(*id, node_fields(node));
            for child in node.children() {
                view.parents.insert(*child, *id);
            }
            if may_have_children(node) {
                view.children.insert(*id, node.children().to_vec());
            }
        }
        let mut pending = vec![view.root];
        while let Some(id) = pending.pop() {
            view.order.push(id);
            pending.extend(view.children_of(id).iter().rev());
        }
        view
    }

    pub(super) fn children_of(&self, id: Id) -> &[Id] {
        self.children.get(&id).map_or(&[], Vec::as_slice)
    }

    pub(super) fn parent_of(&self, id: Id) -> Option<Id> {
        self.parents.get(&id).copied()
    }

    pub(super) fn siblings_before(&self, id: Id) -> &[Id] {
        let Some(parent) = self.parent_of(id) else {
            return &[];
        };
        let siblings = self.children_of(parent);
        siblings
            .iter()
            .position(|sibling| *sibling == id)
            .map_or(&[], |position| &siblings[..position])
    }

    pub(super) fn last_child_among(&self, parent: Id, candidates: &[Id]) -> Option<Id> {
        candidates
            .iter()
            .rev()
            .copied()
            .find(|candidate| self.parent_of(*candidate) == Some(parent))
    }

    pub(super) fn has_same_placement(&self, other: &Self, id: Id) -> bool {
        let (Some(parent), Some(other_parent)) = (self.parent_of(id), other.parent_of(id)) else {
            return false;
        };
        parent == other_parent
            && self.previous_shared_sibling(other, parent, id)
                == other.previous_shared_sibling(self, parent, id)
    }

    pub(super) fn is_within(&self, id: Id, ancestor: Id) -> bool {
        let mut current = Some(id);
        while let Some(id) = current {
            if id == ancestor {
                return true;
            }
            current = self.parent_of(id);
        }
        false
    }

    pub(super) fn detach(&mut self, id: Id) {
        if let Some(parent) = self.parents.remove(&id)
            && let Some(siblings) = self.children.get_mut(&parent)
        {
            siblings.retain(|sibling| *sibling != id);
        }
    }

    pub(super) fn attach(&mut self, id: Id, parent: Id, previous_sibling: Option<Id>) {
        let siblings = self.children.entry(parent).or_default();
        let position = previous_sibling
            .and_then(|previous| siblings.iter().position(|sibling| *sibling == previous))
            .map_or(0, |position| position + 1);
        siblings.insert(position, id);
        self.parents.insert(id, parent);
    }

    pub(super) fn remove(&mut self, id: Id) {
        self.detach(id);
        self.nodes.remove(&id);
        self.children.remove(&id);
    }

    fn previous_shared_sibling(&self, other: &Self, parent: Id, id: Id) -> Option<Id> {
        self.siblings_before(id)
            .iter()
            .rev()
            .copied()
            .find(|sibling| other.parent_of(*sibling) == Some(parent))
    }
}

fn may_have_children(node: &Node) -> bool {
    node.kind.is_container()
        || matches!(
            node.kind,
            NodeKind::Unknown {
                children: Some(_),
                ..
            }
        )
}

fn node_fields(node: &Node) -> Fields {
    match serde_json::to_value(node) {
        Ok(Value::Object(mut fields)) => {
            fields.remove(CHILDREN_FIELD);
            fields
        }
        _ => Fields::new(),
    }
}

pub(super) fn node_type(fields: &Fields) -> &str {
    fields
        .get(TYPE_FIELD)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

pub(super) fn count_redactions(fields: &Fields, counts: &mut HashMap<String, usize>) {
    if matches!(node_type(fields), "redacted" | "redaction") {
        let placeholder = serde_json::to_string(fields).unwrap_or_default();
        *counts.entry(placeholder).or_default() += 1;
    }
    visit_objects(fields.values(), &mut |object| {
        count_redactions(object, counts);
    });
}

pub(super) fn collect_cited_sources<'a>(fields: &'a Fields, cited: &mut HashSet<&'a str>) {
    if node_type(fields) == "citation"
        && let Some(sources) = fields.get("sources").and_then(Value::as_array)
    {
        cited.extend(sources.iter().filter_map(Value::as_str));
    }
    visit_objects(fields.values(), &mut |object| {
        collect_cited_sources(object, cited);
    });
}

fn visit_objects<'a>(
    values: impl IntoIterator<Item = &'a Value>,
    visit: &mut dyn FnMut(&'a Fields),
) {
    for value in values {
        match value {
            Value::Array(items) => visit_objects(items, visit),
            Value::Object(fields) => visit(fields),
            _ => {}
        }
    }
}

pub(super) fn aspect_of(node_type: &str, field: &str) -> Aspect {
    if matches!(
        field,
        "frames" | "layouts" | "style" | "stylePreset" | "name" | "locked"
    ) {
        return Aspect::Presentation;
    }
    match (node_type, field) {
        ("heading", "content")
        | ("text", "blocks")
        | ("figure", "media" | "alt" | "decorative" | "caption")
        | ("facts", "entries")
        | ("path", "alt")
        | ("table", "columns" | "rows" | "headerRows" | "headerColumns" | "caption")
        | (
            "chart",
            "chart" | "title" | "description" | "categories" | "series" | "unit" | "xAxis"
            | "yAxis" | "horizontal" | "stacked" | "caption",
        )
        | ("formula", "tex" | "alt" | "caption")
        | ("connector", "from" | "to" | "alt") => Aspect::Content,
        ("article" | "profile", "palette" | "stylePresets")
        | ("shape", "shape" | "fill")
        | ("path", "width" | "height" | "points" | "closed" | "stroke" | "fill")
        | ("figure", "crop" | "fit")
        | ("table", "lines")
        | ("chart", "legend" | "values")
        | ("connector", "route" | "stroke" | "start" | "end" | "z") => Aspect::Presentation,
        _ => Aspect::Unknown,
    }
}

pub(super) fn aspect_fields(fields: &Fields, aspect: Aspect) -> Fields {
    let node_type = node_type(fields);
    fields
        .iter()
        .filter(|(field, _)| field.as_str() != TYPE_FIELD && aspect_of(node_type, field) == aspect)
        .map(|(field, value)| (field.clone(), value.clone()))
        .collect()
}

pub(super) fn has_equal_aspect(left: &Fields, right: &Fields, aspect: Aspect) -> bool {
    let node_type = node_type(left);
    let differs = |fields: &Fields, other: &Fields| {
        fields.iter().any(|(field, value)| {
            field.as_str() != TYPE_FIELD
                && aspect_of(node_type, field) == aspect
                && other.get(field) != Some(value)
        })
    };
    !differs(left, right) && !differs(right, left)
}

pub(super) fn aspect_fragment(fields: &Fields, aspect: Aspect) -> Value {
    let mut fragment = aspect_fields(fields, aspect);
    fragment.insert(
        TYPE_FIELD.to_owned(),
        Value::String(node_type(fields).to_owned()),
    );
    Value::Object(fragment)
}

pub(super) fn find_moved_nodes(from: &DocumentView, to: &DocumentView) -> HashSet<Id> {
    let mut moved = HashSet::new();
    for id in &to.order {
        if *id != to.root && from.nodes.contains_key(id) && from.parent_of(*id) != to.parent_of(*id)
        {
            moved.insert(*id);
        }
    }
    for (parent, children) in &to.children {
        let previous: HashMap<Id, usize> = from
            .children_of(*parent)
            .iter()
            .enumerate()
            .map(|(position, child)| (*child, position))
            .collect();
        let shared: Vec<(Id, usize)> = children
            .iter()
            .filter_map(|child| previous.get(child).map(|position| (*child, *position)))
            .collect();
        moved.extend(find_out_of_order(&shared));
    }
    moved
}

fn find_out_of_order(sequence: &[(Id, usize)]) -> Vec<Id> {
    let mut tails: Vec<usize> = Vec::new();
    let mut previous: Vec<Option<usize>> = vec![None; sequence.len()];
    for (index, (_, position)) in sequence.iter().enumerate() {
        let length = tails.partition_point(|tail| sequence[*tail].1 < *position);
        previous[index] = length.checked_sub(1).map(|shorter| tails[shorter]);
        if length == tails.len() {
            tails.push(index);
        } else {
            tails[length] = index;
        }
    }
    let mut in_order = vec![false; sequence.len()];
    let mut current = tails.last().copied();
    while let Some(index) = current {
        in_order[index] = true;
        current = previous[index];
    }
    sequence
        .iter()
        .zip(in_order)
        .filter(|(_, in_order)| !in_order)
        .map(|((id, _), _)| *id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_aspect_of_every_field() {
        let document: Value = serde_json::from_str(include_str!(
            "../../../../rhemon_app/src/lib/fixtures/documents/platonic-solids.json"
        ))
        .unwrap();
        for node in document["nodes"].as_object().unwrap().values() {
            let fields = node.as_object().unwrap();
            for field in fields.keys() {
                let is_known = matches!(field.as_str(), TYPE_FIELD | CHILDREN_FIELD)
                    || aspect_of(node_type(fields), field) != Aspect::Unknown;
                assert!(is_known, "{} {field}", node_type(fields));
            }
        }
    }
}

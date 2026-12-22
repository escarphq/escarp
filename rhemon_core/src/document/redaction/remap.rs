// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::{Map, Value};

use super::IdMapping;
use crate::document::Id;

pub fn remap_ids(value: &Value, mapping: &IdMapping) -> Value {
    let Value::Object(document) = value else {
        return value.clone();
    };
    let mut remapped = document.clone();
    if let Some(root) = document.get("root") {
        remapped.insert("root".to_owned(), remap_id(root, mapping));
    }
    if let Some(Value::Object(nodes)) = document.get("nodes") {
        remapped.insert(
            "nodes".to_owned(),
            Value::Object(remap_keyed(nodes, mapping, remap_node)),
        );
    }
    if let Some(Value::Object(sources)) = document.get("sources") {
        remapped.insert(
            "sources".to_owned(),
            Value::Object(remap_keyed(sources, mapping, |source, _| source.clone())),
        );
    }
    Value::Object(remapped)
}

fn remap_keyed(
    entries: &Map<String, Value>,
    mapping: &IdMapping,
    remap_value: impl Fn(&Value, &IdMapping) -> Value,
) -> Map<String, Value> {
    entries
        .iter()
        .map(|(key, value)| (remap_key(key, mapping), remap_value(value, mapping)))
        .collect()
}

fn remap_key(key: &str, mapping: &IdMapping) -> String {
    key.parse::<Id>()
        .ok()
        .and_then(|id| mapping.get(id))
        .map_or_else(|| key.to_owned(), |fresh| fresh.to_string())
}

fn remap_id(value: &Value, mapping: &IdMapping) -> Value {
    Id::from_json(value)
        .and_then(|id| mapping.get(id))
        .map_or_else(|| value.clone(), |fresh| Value::String(fresh.to_string()))
}

fn remap_ids_in(values: &[Value], mapping: &IdMapping) -> Vec<Value> {
    values
        .iter()
        .map(|value| remap_id(value, mapping))
        .collect()
}

fn remap_each(
    values: &[Value],
    mapping: &IdMapping,
    remap_value: impl Fn(&Value, &IdMapping) -> Value,
) -> Vec<Value> {
    values
        .iter()
        .map(|value| remap_value(value, mapping))
        .collect()
}

fn remap_field(
    object: &mut Map<String, Value>,
    key: &str,
    mapping: &IdMapping,
    remap_value: impl Fn(&Value, &IdMapping) -> Value,
) {
    if let Some(value) = object.get(key) {
        let remapped = remap_value(value, mapping);
        object.insert(key.to_owned(), remapped);
    }
}

fn remap_array_field(
    object: &mut Map<String, Value>,
    key: &str,
    mapping: &IdMapping,
    remap_item: impl Fn(&Value, &IdMapping) -> Value,
) {
    remap_field(object, key, mapping, |value, mapping| match value {
        Value::Array(items) => Value::Array(remap_each(items, mapping, &remap_item)),
        other => other.clone(),
    });
}

fn remap_node(node: &Value, mapping: &IdMapping) -> Value {
    let Value::Object(fields) = node else {
        return node.clone();
    };
    let mut remapped = fields.clone();
    remap_field(
        &mut remapped,
        "children",
        mapping,
        |value, mapping| match value {
            Value::Array(children) => Value::Array(remap_ids_in(children, mapping)),
            other => other.clone(),
        },
    );
    match fields.get("type").and_then(Value::as_str) {
        Some("heading") => remap_array_field(&mut remapped, "content", mapping, remap_inline),
        Some("text") => remap_array_field(&mut remapped, "blocks", mapping, remap_block),
        Some("figure" | "chart" | "formula") => {
            remap_array_field(&mut remapped, "caption", mapping, remap_inline);
        }
        Some("table") => {
            remap_array_field(&mut remapped, "caption", mapping, remap_inline);
            remap_array_field(&mut remapped, "rows", mapping, remap_row);
        }
        Some("connector") => {
            remap_field(&mut remapped, "from", mapping, remap_connector_end);
            remap_field(&mut remapped, "to", mapping, remap_connector_end);
        }
        Some("facts") => remap_array_field(&mut remapped, "entries", mapping, remap_entry),
        Some("article" | "profile") => {
            remap_array_field(&mut remapped, "palette", mapping, remap_root_entry);
            remap_array_field(&mut remapped, "stylePresets", mapping, remap_root_entry);
        }
        _ => {}
    }
    remap_field(&mut remapped, "stylePreset", mapping, remap_id);
    Value::Object(remapped)
}

fn remap_block(block: &Value, mapping: &IdMapping) -> Value {
    let Value::Object(fields) = block else {
        return block.clone();
    };
    let mut remapped = fields.clone();
    match fields.get("type").and_then(Value::as_str) {
        Some("paragraph") => {
            remap_field(&mut remapped, "id", mapping, remap_id);
            remap_array_field(&mut remapped, "content", mapping, remap_inline);
        }
        Some("quote") => {
            remap_field(&mut remapped, "id", mapping, remap_id);
            remap_array_field(&mut remapped, "content", mapping, remap_inline);
            remap_array_field(&mut remapped, "attribution", mapping, remap_inline);
        }
        Some("list") => {
            remap_field(&mut remapped, "id", mapping, remap_id);
            remap_array_field(&mut remapped, "items", mapping, remap_content_owner);
        }
        _ => {}
    }
    Value::Object(remapped)
}

fn remap_row(row: &Value, mapping: &IdMapping) -> Value {
    let Value::Object(fields) = row else {
        return row.clone();
    };
    let mut remapped = fields.clone();
    remap_array_field(&mut remapped, "cells", mapping, remap_content_owner);
    Value::Object(remapped)
}

fn remap_connector_end(end: &Value, mapping: &IdMapping) -> Value {
    let Value::Object(fields) = end else {
        return end.clone();
    };
    let mut remapped = fields.clone();
    remap_field(&mut remapped, "node", mapping, remap_id);
    Value::Object(remapped)
}

fn remap_content_owner(owner: &Value, mapping: &IdMapping) -> Value {
    let Value::Object(fields) = owner else {
        return owner.clone();
    };
    let mut remapped = fields.clone();
    remap_field(&mut remapped, "id", mapping, remap_id);
    remap_array_field(&mut remapped, "content", mapping, remap_inline);
    Value::Object(remapped)
}

fn remap_root_entry(entry: &Value, mapping: &IdMapping) -> Value {
    let Value::Object(fields) = entry else {
        return entry.clone();
    };
    let mut remapped = fields.clone();
    remap_field(&mut remapped, "id", mapping, remap_id);
    Value::Object(remapped)
}

fn remap_entry(entry: &Value, mapping: &IdMapping) -> Value {
    let Value::Object(fields) = entry else {
        return entry.clone();
    };
    let mut remapped = fields.clone();
    remap_field(&mut remapped, "id", mapping, remap_id);
    remap_array_field(&mut remapped, "label", mapping, remap_inline);
    remap_array_field(&mut remapped, "value", mapping, remap_inline);
    Value::Object(remapped)
}

fn remap_inline(inline: &Value, mapping: &IdMapping) -> Value {
    let Value::Object(fields) = inline else {
        return inline.clone();
    };
    if fields.get("type").and_then(Value::as_str) != Some("citation") {
        return inline.clone();
    }
    let mut remapped = fields.clone();
    remap_field(&mut remapped, "id", mapping, remap_id);
    remap_field(
        &mut remapped,
        "sources",
        mapping,
        |value, mapping| match value {
            Value::Array(sources) => Value::Array(remap_ids_in(sources, mapping)),
            other => other.clone(),
        },
    );
    Value::Object(remapped)
}

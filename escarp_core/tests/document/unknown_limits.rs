// SPDX-License-Identifier: AGPL-3.0-only

use escarp_core::document::{
    Document, ErrorCode,
    limits::{MAX_CONTENT_ITEMS, MAX_INLINE_ELEMENTS, MAX_MARKS_PER_RUN, MAX_NODES},
};
use serde_json::{Value, json};

use crate::fixtures::*;

const SERDE_JSON_RECURSION_LIMIT: usize = 128;
const CONTENT_ITEMS_OUTSIDE_INTRO: usize = 2;

fn with_intro_blocks(blocks: Vec<Value>) -> Value {
    let mut document = article();
    document["nodes"][INTRO]["blocks"] = Value::Array(blocks);
    document
}

fn with_intro_content(content: Vec<Value>) -> Value {
    let mut document = article();
    document["nodes"][INTRO] = paragraph_node(PARAGRAPH, Value::Array(content));
    document
}

fn with_marks(marks: Vec<Value>) -> Value {
    with_intro_content(vec![
        json!({ "type": "text", "text": "marked", "marks": marks }),
    ])
}

fn unknown_marks(count: usize) -> Vec<Value> {
    (0..count)
        .map(|number| json!({ "type": format!("x-mark-{number}") }))
        .collect()
}

fn nested_array(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

fn with_unknown_field_json(field: &str) -> Vec<u8> {
    let document = serde_json::to_string(&article()).unwrap();
    let field = format!("{{\"extension\":{field},");
    document.replacen('{', &field, 1).into_bytes()
}

#[test]
fn counts_unknown_blocks_as_content_items() {
    let limit = MAX_CONTENT_ITEMS - CONTENT_ITEMS_OUTSIDE_INTRO;
    let divider = json!({ "type": "divider", "style": "dotted" });

    assert!(Document::from_value(with_intro_blocks(vec![divider.clone(); limit])).is_ok());
    assert_eq!(
        rejection(with_intro_blocks(vec![divider; limit + 1])),
        ErrorCode::LimitExceeded
    );
}

#[test]
fn counts_unknown_and_known_blocks_alike() {
    let limit = MAX_CONTENT_ITEMS - CONTENT_ITEMS_OUTSIDE_INTRO;
    let mut blocks = vec![json!({ "type": "divider" }); limit];
    blocks.push(json!({ "type": "paragraph", "id": PARAGRAPH, "content": [] }));

    assert_eq!(
        rejection(with_intro_blocks(blocks)),
        ErrorCode::LimitExceeded
    );
}

#[test]
fn counts_unknown_inline_elements() {
    let formula = json!({ "type": "formula", "tex": "x" });

    assert!(
        Document::from_value(with_intro_content(vec![
            formula.clone();
            MAX_INLINE_ELEMENTS
        ]))
        .is_ok()
    );
    assert_eq!(
        rejection(with_intro_content(vec![formula; MAX_INLINE_ELEMENTS + 1])),
        ErrorCode::LimitExceeded
    );
}

#[test]
fn counts_unknown_marks() {
    assert!(Document::from_value(with_marks(unknown_marks(MAX_MARKS_PER_RUN))).is_ok());
    assert_eq!(
        rejection(with_marks(unknown_marks(MAX_MARKS_PER_RUN + 1))),
        ErrorCode::LimitExceeded
    );
}

#[test]
fn counts_unknown_nodes() {
    let mut document = article();
    let nodes = document["nodes"].as_object_mut().unwrap();
    let existing = nodes.len();
    for number in 0..=MAX_NODES - existing {
        let node = id(10_000 + u32::try_from(number).unwrap());
        nodes.insert(node, json!({ "type": "widget" }));
    }

    assert_eq!(rejection(document), ErrorCode::LimitExceeded);
}

#[test]
fn limits_the_children_of_unknown_nodes() {
    let mut document = article();
    document["nodes"][&id(100)] = json!({
        "type": "cluster",
        "children": vec![id(101); MAX_NODES + 1]
    });

    assert_eq!(rejection(document), ErrorCode::LimitExceeded);
}

#[test]
fn bounds_unknown_payload_nesting_by_the_json_recursion_limit() {
    let accepted = with_unknown_field_json(&nested_array(SERDE_JSON_RECURSION_LIMIT - 2));
    let rejected = with_unknown_field_json(&nested_array(SERDE_JSON_RECURSION_LIMIT));

    assert!(Document::from_slice(&accepted).is_ok());
    assert_eq!(
        Document::from_slice(&rejected).unwrap_err().code(),
        ErrorCode::InvalidDocument
    );
}

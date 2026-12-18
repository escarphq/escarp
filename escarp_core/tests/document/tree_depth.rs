// SPDX-License-Identifier: AGPL-3.0-only

use escarp_core::document::{
    Document, ErrorCode,
    limits::{MAX_SECTION_DEPTH, MAX_TREE_DEPTH},
};
use serde_json::{Value, json};

use crate::fixtures::*;

const FIRST_NESTED_ID: u32 = 1_000;

fn append_child(document: &mut Value, parent: &str, child: &str) {
    document["nodes"][parent]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(child));
}

fn nest_unknown_nodes(document: &mut Value, parent: &str, count: usize) -> String {
    let mut parent = parent.to_owned();
    for offset in 0..count {
        let node = id(FIRST_NESTED_ID + u32::try_from(offset).unwrap());
        document["nodes"][&node] = json!({ "type": "cluster", "children": [] });
        append_child(document, &parent, &node);
        parent = node;
    }
    parent
}

fn nest_sections(document: &mut Value, count: usize) -> String {
    let mut parent = ARTICLE.to_owned();
    for offset in 0..count {
        let base = 2_000 + u32::try_from(offset).unwrap() * 2;
        let (section, heading_id) = (id(base), id(base + 1));
        document["nodes"][&section] = json!({ "type": "section", "children": [heading_id] });
        document["nodes"][&heading_id] = heading("Nested");
        append_child(document, &parent, &section);
        parent = section;
    }
    parent
}

fn depth_error(document: Value) -> (ErrorCode, String) {
    let error = Document::from_value(document).unwrap_err();
    (error.code(), error.location().unwrap().to_string())
}

#[test]
fn accepts_unknown_nodes_nested_up_to_the_limit() {
    let mut document = article();
    nest_unknown_nodes(&mut document, ARTICLE, MAX_TREE_DEPTH - 1);

    assert!(Document::from_value(document).is_ok());
}

#[test]
fn rejects_unknown_nodes_nested_beyond_the_limit() {
    let mut document = article();
    let deepest = nest_unknown_nodes(&mut document, ARTICLE, MAX_TREE_DEPTH);

    assert_eq!(depth_error(document), (ErrorCode::TreeTooDeep, deepest));
}

#[test]
fn counts_known_leaves_below_unknown_nodes() {
    let mut at_limit = article();
    let innermost = nest_unknown_nodes(&mut at_limit, ARTICLE, MAX_TREE_DEPTH - 2);
    at_limit["nodes"][&id(3_000)] = paragraph_node(&id(3_001), json!([]));
    append_child(&mut at_limit, &innermost, &id(3_000));
    let mut beyond_limit = article();
    let innermost = nest_unknown_nodes(&mut beyond_limit, ARTICLE, MAX_TREE_DEPTH - 1);
    beyond_limit["nodes"][&id(3_000)] = paragraph_node(&id(3_001), json!([]));
    append_child(&mut beyond_limit, &innermost, &id(3_000));

    assert!(Document::from_value(at_limit).is_ok());
    assert_eq!(
        depth_error(beyond_limit),
        (ErrorCode::TreeTooDeep, id(3_000))
    );
}

#[test]
fn counts_sections_toward_the_tree_depth() {
    let mut at_limit = article();
    let deepest_section = nest_sections(&mut at_limit, MAX_SECTION_DEPTH);
    nest_unknown_nodes(
        &mut at_limit,
        &deepest_section,
        MAX_TREE_DEPTH - 1 - MAX_SECTION_DEPTH,
    );
    let mut beyond_limit = article();
    let deepest_section = nest_sections(&mut beyond_limit, MAX_SECTION_DEPTH);
    let deepest = nest_unknown_nodes(
        &mut beyond_limit,
        &deepest_section,
        MAX_TREE_DEPTH - MAX_SECTION_DEPTH,
    );

    assert!(Document::from_value(at_limit).is_ok());
    assert_eq!(depth_error(beyond_limit), (ErrorCode::TreeTooDeep, deepest));
}

#[test]
fn reports_the_tree_depth_code() {
    let mut document = article();
    nest_unknown_nodes(&mut document, ARTICLE, MAX_TREE_DEPTH);

    let error = Document::from_value(document).unwrap_err();

    assert_eq!(error.code().as_str(), "tree_too_deep");
}

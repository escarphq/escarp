// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{BlockKind, Document, ErrorCode, InlineKind, MarkKind, NodeKind};
use serde_json::{Value, json};

use crate::fixtures::*;

const GROUP: &str = "00000000-0000-7000-8000-000000000100";
const HIDDEN: &str = "00000000-0000-7000-8000-000000000101";
const HIDDEN_PARAGRAPH: &str = "00000000-0000-7000-8000-000000000102";

fn with_hidden_node(mut document: Value, hidden: Value) -> Value {
    document["nodes"][GROUP] = json!({ "type": "cluster", "children": [HIDDEN] });
    document["nodes"][HIDDEN] = hidden;
    document["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(GROUP));
    document
}

fn hidden_paragraph(content: Value) -> Value {
    paragraph_node(HIDDEN_PARAGRAPH, content)
}

fn unknown_content_error(document: Value, base: Option<Value>) -> ErrorCode {
    let base = base.map(parse);
    parse(document)
        .check_unknown_content(base.as_ref())
        .unwrap_err()
        .code()
}

fn serialized_without_duplicate_keys(document: &Document) -> bool {
    let direct = serde_json::to_string(document).unwrap();
    let normalized = serde_json::to_string(&serde_json::to_value(document).unwrap()).unwrap();
    direct.len() == normalized.len()
}

#[test]
fn validates_known_nodes_inside_unknown_nodes() {
    let valid = with_hidden_node(article(), hidden_paragraph(json!([])));
    let invalid_text = with_hidden_node(
        article(),
        hidden_paragraph(json!([{ "type": "text", "text": "" }])),
    );
    let unsafe_link = with_hidden_node(
        article(),
        hidden_paragraph(json!([{
            "type": "text",
            "text": "click",
            "marks": [{ "type": "link", "href": "javascript:alert(1)" }]
        }])),
    );
    let unknown_source = with_hidden_node(
        article(),
        hidden_paragraph(json!([{ "type": "citation", "id": id(103), "sources": [id(999)] }])),
    );
    let duplicate_id = with_hidden_node(article(), paragraph_node(PARAGRAPH, json!([])));

    assert!(Document::from_value(valid).is_ok());
    assert_eq!(rejection(invalid_text), ErrorCode::InvalidText);
    assert_eq!(rejection(unsafe_link), ErrorCode::InvalidLink);
    assert_eq!(rejection(unknown_source), ErrorCode::UnknownSource);
    assert_eq!(rejection(duplicate_id), ErrorCode::DuplicateId);
}

#[test]
fn applies_frame_rules_to_nodes_inside_unknown_nodes() {
    let mut framed = with_hidden_node(article_with_wide_layout(), hidden_paragraph(json!([])));
    framed["nodes"][HIDDEN]["frames"] =
        json!({ "wide": { "x": 0, "y": 0, "width": 10, "height": 10, "z": 0 } });
    let unframed = with_hidden_node(article_with_wide_layout(), hidden_paragraph(json!([])));
    let mut foreign_frame = framed.clone();
    foreign_frame["nodes"][HIDDEN]["frames"]["compact"] =
        json!({ "x": 0, "y": 0, "width": 10, "height": 10, "z": 0 });
    let mut invalid_frame = framed.clone();
    invalid_frame["nodes"][HIDDEN]["frames"]["wide"]["width"] = json!(0);

    assert!(Document::from_value(framed).is_ok());
    assert_eq!(rejection(unframed), ErrorCode::MissingFrame);
    assert_eq!(rejection(foreign_frame), ErrorCode::FrameWithoutLayout);
    assert_eq!(rejection(invalid_frame), ErrorCode::InvalidFrame);
}

#[test]
fn applies_tree_rules_to_children_of_unknown_nodes() {
    let mut shared_child = with_hidden_node(article(), hidden_paragraph(json!([])));
    shared_child["nodes"][GROUP]["children"] = json!([HIDDEN, INTRO]);
    let mut missing_child = with_hidden_node(article(), hidden_paragraph(json!([])));
    missing_child["nodes"][GROUP]["children"] = json!([HIDDEN, id(999)]);
    let mut orphan_group = with_hidden_node(article(), hidden_paragraph(json!([])));
    orphan_group["nodes"][ARTICLE]["children"] =
        json!([TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE]);
    let mut cycle = with_hidden_node(article(), json!({ "type": "cluster", "children": [GROUP] }));
    cycle["nodes"][ARTICLE]["children"] = json!([TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE]);

    assert_eq!(rejection(shared_child), ErrorCode::MultipleParents);
    assert_eq!(rejection(missing_child), ErrorCode::MissingNode);
    let orphan_error = Document::from_value(orphan_group).unwrap_err();
    assert_eq!(orphan_error.code(), ErrorCode::OrphanNode);
    assert_eq!(orphan_error.location().unwrap().to_string(), GROUP);
    assert_eq!(rejection(cycle), ErrorCode::Cycle);
}

#[test]
fn rejects_structural_nodes_inside_unknown_nodes() {
    let heading_inside = with_hidden_node(article(), heading("Hidden"));
    let mut article_inside = with_hidden_node(
        article(),
        json!({ "type": "article", "children": [id(103)] }),
    );
    article_inside["nodes"][&id(103)] = heading("Hidden");
    let mut section_inside = with_hidden_node(
        article(),
        json!({ "type": "section", "children": [id(103)] }),
    );
    section_inside["nodes"][&id(103)] = heading("Hidden");

    assert_eq!(rejection(heading_inside), ErrorCode::MisplacedHeading);
    assert_eq!(rejection(article_inside), ErrorCode::InvalidRoot);
    assert_eq!(rejection(section_inside), ErrorCode::InvalidChildren);
}

#[test]
fn keeps_unknown_fields_out_of_known_fields() {
    let mut document = article();
    document["nodes"][INTRO]["blocks"][0]["content"][1]["marks"] =
        json!([{ "type": "strong", "href": "javascript:alert(1)" }]);
    document["nodes"][FIGURE]["src"] = json!("javascript:alert(1)");
    document["nodes"][SHAPE]["Type"] = json!("text");
    document["nodes"][SHAPE]["Fill"] = json!("url(javascript:alert(1))");

    let parsed = parse(document.clone());
    let figure = parsed.node(FIGURE.parse().unwrap()).unwrap();
    let shape = parsed.node(SHAPE.parse().unwrap()).unwrap();
    let NodeKind::Text { blocks } = &parsed.node(INTRO.parse().unwrap()).unwrap().kind else {
        panic!("intro is not a text node");
    };
    let BlockKind::Paragraph { content, .. } = &blocks[0].kind else {
        panic!("first block is not a paragraph");
    };
    let InlineKind::Text { marks, .. } = &content[1].kind else {
        panic!("second inline is not a text run");
    };

    assert_eq!(marks[0].kind, MarkKind::Strong);
    assert!(marks[0].extra.contains_key("href"));
    assert!(figure.extra.contains_key("src"));
    assert!(matches!(shape.kind, NodeKind::Shape { ref fill, .. } if fill == "#336699"));
    assert!(serialized_without_duplicate_keys(&parsed));
    assert_eq!(
        unknown_content_error(document, None),
        ErrorCode::UnknownContent
    );
}

#[test]
fn never_treats_malformed_known_fields_as_unknown_content() {
    let mut wrong_alt = article();
    wrong_alt["nodes"][FIGURE]["alt"] = json!(5);
    let mut wrong_frames = article_with_wide_layout();
    wrong_frames["nodes"][SHAPE]["frames"] = json!("wide");
    let mut wrong_marks = article();
    wrong_marks["nodes"][INTRO]["blocks"][0]["content"][0]["marks"] = json!("strong");

    assert_eq!(rejection(wrong_alt), ErrorCode::InvalidFigure);
    assert_eq!(rejection(wrong_frames), ErrorCode::InvalidFrame);
    assert_eq!(rejection(wrong_marks), ErrorCode::InvalidText);
}

#[test]
fn treats_case_variants_of_known_types_as_unknown_content() {
    let mut document = article();
    document["nodes"][INTRO]["type"] = json!("Text");

    let parsed = parse(document.clone());

    assert!(
        parsed
            .node(INTRO.parse().unwrap())
            .unwrap()
            .kind
            .is_unknown()
    );
    assert_eq!(
        unknown_content_error(document, None),
        ErrorCode::UnknownContent
    );
}

#[test]
fn rejects_single_byte_changes_to_unknown_content() {
    let mut base = article();
    base["license"] = json!({ "name": "CC-BY-SA-4.0", "version": 4 });
    base["nodes"][INTRO]["blocks"][0]["align"] = json!("center");
    let mut changed_string = base.clone();
    changed_string["license"]["name"] = json!("CC-BY-SA-4.1");
    let mut changed_number = base.clone();
    changed_number["license"]["version"] = json!(5);
    let mut changed_number_type = base.clone();
    changed_number_type["license"]["version"] = json!(4.0);
    let mut renamed_key = base.clone();
    renamed_key["nodes"][INTRO]["blocks"][0]
        .as_object_mut()
        .unwrap()
        .remove("align");
    renamed_key["nodes"][INTRO]["blocks"][0]["alien"] = json!("center");

    for document in [
        changed_string,
        changed_number,
        changed_number_type,
        renamed_key,
    ] {
        assert_eq!(
            unknown_content_error(document, Some(base.clone())),
            ErrorCode::UnknownContent
        );
    }
}

#[test]
fn rejects_unknown_content_moved_between_owners() {
    let mut base = article();
    base["license"] = json!("CC-BY-SA-4.0");
    base["sources"][BOOK]["note"] = json!("checked");
    let mut document_to_node = base.clone();
    document_to_node.as_object_mut().unwrap().remove("license");
    document_to_node["nodes"][ARTICLE]["license"] = json!("CC-BY-SA-4.0");
    let mut source_to_source = base.clone();
    source_to_source["sources"][BOOK]
        .as_object_mut()
        .unwrap()
        .remove("note");
    source_to_source["sources"][PAPER]["note"] = json!("checked");
    let mut source_to_document = base.clone();
    source_to_document["sources"][BOOK]
        .as_object_mut()
        .unwrap()
        .remove("note");
    source_to_document["note"] = json!("checked");

    for document in [document_to_node, source_to_source, source_to_document] {
        assert_eq!(
            unknown_content_error(document, Some(base.clone())),
            ErrorCode::UnknownContent
        );
    }
}

#[test]
fn accepts_repeated_copies_of_a_base_fragment_within_its_owner() {
    let mut base = article();
    base["nodes"][INTRO]["blocks"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "type": "divider" }));
    let mut document = base.clone();
    document["nodes"][INTRO]["blocks"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "type": "divider" }));

    assert!(
        parse(document)
            .check_unknown_content(Some(&parse(base)))
            .is_ok()
    );
}

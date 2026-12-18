// SPDX-License-Identifier: AGPL-3.0-only

use escarp_core::document::{Document, DocumentError, ErrorCode};
use serde_json::{Value, json};

use crate::fixtures::*;

const WIDGET: &str = "00000000-0000-7000-8000-000000000100";

fn with_widget(mut document: Value) -> Value {
    document["nodes"][WIDGET] = json!({ "type": "poll", "question": "Useful?", "options": [1, 2] });
    document["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(WIDGET));
    document
}

fn with_unknown_fields(mut document: Value) -> Value {
    document["license"] = json!("CC-BY-SA-4.0");
    document["sources"][BOOK]["note"] = json!("checked");
    let paragraph = &mut document["nodes"][INTRO]["blocks"][0];
    paragraph["align"] = json!("center");
    paragraph["content"][1]["marks"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "type": "highlight" }));
    paragraph["content"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "type": "formula", "tex": "x" }));
    document
}

fn check(document: Value, base: Option<Value>) -> Result<(), DocumentError> {
    let base = base.map(parse);
    parse(document).check_unknown_content(base.as_ref())
}

#[test]
fn accepts_documents_without_unknown_content() {
    assert!(check(article(), None).is_ok());
    assert!(check(article(), Some(with_widget(article()))).is_ok());
}

#[test]
fn rejects_unknown_content_without_a_base_revision() {
    let mut document_field = article();
    document_field["license"] = json!("CC-BY-SA-4.0");
    let mut source_field = article();
    source_field["sources"][BOOK]["note"] = json!("checked");
    let mut layout_field = article_with_wide_layout();
    layout_field["nodes"][ARTICLE]["layouts"]["wide"]["grid"] = json!(8);
    let mut unknown_mode = article();
    unknown_mode["nodes"][ARTICLE]["layouts"] = json!({ "compact": { "mode": "stack" } });
    let mut document_layouts = article();
    document_layouts["layouts"] = json!({ "wide": { "width": 1200, "height": 2400 } });
    let mut frame_field = article_with_wide_layout();
    frame_field["nodes"][SHAPE]["frames"]["wide"]["opacity"] = json!(0.5);
    let mut unknown_mark = article();
    unknown_mark["nodes"][INTRO]["blocks"][0]["content"][0]["marks"] =
        json!([{ "type": "highlight" }]);

    for document in [
        document_field,
        source_field,
        layout_field,
        unknown_mode,
        document_layouts,
        frame_field,
        unknown_mark,
        with_widget(article()),
    ] {
        assert_eq!(
            check(document, None).unwrap_err().code(),
            ErrorCode::UnknownContent
        );
    }
}

#[test]
fn reports_the_owner_of_unknown_content() {
    let error = check(with_widget(article()), None).unwrap_err();

    assert_eq!(error.code().as_str(), "unknown_content");
    assert_eq!(error.location().unwrap().to_string(), WIDGET);
}

#[test]
fn accepts_unknown_content_that_is_unchanged_from_the_base() {
    let document = with_widget(with_unknown_fields(article()));

    assert!(check(document.clone(), Some(document)).is_ok());
}

#[test]
fn accepts_edits_to_known_content_around_unknown_fragments() {
    let base = with_unknown_fields(article());
    let mut document = base.clone();
    let paragraph = &mut document["nodes"][INTRO]["blocks"][0];
    paragraph["content"][0]["text"] = json!("Escarp is a free ");
    paragraph["content"][2]["text"] = json!(" reference work.");
    paragraph["content"][1]["marks"][1]["href"] = json!("https://example.org/free");
    document["nodes"][INTRO]["blocks"]
        .as_array_mut()
        .unwrap()
        .swap(0, 1);
    document["sources"][BOOK]["csl"]["title"] = json!("A Short History of Escarp");

    assert!(check(document, Some(base)).is_ok());
}

#[test]
fn rejects_changed_unknown_fragments() {
    let base = with_unknown_fields(article());
    let mut changed_field = base.clone();
    changed_field["nodes"][INTRO]["blocks"][0]["align"] = json!("right");
    let mut changed_inline = base.clone();
    changed_inline["nodes"][INTRO]["blocks"][0]["content"][4]["tex"] = json!("y");
    let mut changed_mark = base.clone();
    changed_mark["nodes"][INTRO]["blocks"][0]["content"][1]["marks"][2]["color"] = json!("red");
    let mut changed_document_field = base.clone();
    changed_document_field["license"] = json!("CC0-1.0");

    for document in [
        changed_field,
        changed_inline,
        changed_mark,
        changed_document_field,
    ] {
        assert_eq!(
            check(document, Some(base.clone())).unwrap_err().code(),
            ErrorCode::UnknownContent
        );
    }
}

#[test]
fn rejects_unknown_content_moved_to_another_owner() {
    let base = with_unknown_fields(article());
    let mut document = base.clone();
    document["nodes"][INTRO]["blocks"][0]
        .as_object_mut()
        .unwrap()
        .remove("align");
    document["nodes"][HISTORY_TEXT]["blocks"][0]["align"] = json!("center");

    let error = check(document, Some(base)).unwrap_err();

    assert_eq!(error.code(), ErrorCode::UnknownContent);
    assert_eq!(error.location().unwrap().to_string(), HISTORY_TEXT);
}

#[test]
fn rejects_unknown_fields_moved_to_another_kind_of_object() {
    let base = with_unknown_fields(article());
    let mut document = base.clone();
    document["nodes"][INTRO]["blocks"][0]
        .as_object_mut()
        .unwrap()
        .remove("align");
    document["nodes"][INTRO]["align"] = json!("center");

    assert_eq!(
        check(document, Some(base)).unwrap_err().code(),
        ErrorCode::UnknownContent
    );
}

#[test]
fn allows_unknown_nodes_to_move_and_change_frames() {
    let mut base = with_widget(article_with_wide_layout());
    base["nodes"][WIDGET]["frames"] =
        json!({ "wide": { "x": 0, "y": 900, "width": 400, "height": 200, "z": 1 } });
    let mut document = base.clone();
    document["nodes"][WIDGET]["frames"]["wide"] =
        json!({ "x": 300, "y": 50, "width": 500, "height": 250, "rotation": 5, "z": 9 });
    document["nodes"][ARTICLE]["children"] = json!([TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE]);
    document["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, WIDGET, HISTORY_TEXT]);

    assert!(check(document, Some(base)).is_ok());
}

#[test]
fn rejects_changes_inside_unknown_nodes() {
    let base = with_widget(article());
    let mut changed_field = base.clone();
    changed_field["nodes"][WIDGET]["question"] = json!("Helpful?");
    let mut changed_type = base.clone();
    changed_type["nodes"][WIDGET]["type"] = json!("survey");
    let mut changed_children = base.clone();
    changed_children["nodes"][WIDGET]["children"] = json!([]);
    let mut new_id = base.clone();
    let widget = new_id["nodes"]
        .as_object_mut()
        .unwrap()
        .remove(WIDGET)
        .unwrap();
    new_id["nodes"][&id(200)] = widget;
    new_id["nodes"][ARTICLE]["children"] =
        json!([TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE, id(200)]);

    for document in [changed_field, changed_type, changed_children, new_id] {
        assert_eq!(
            check(document, Some(base.clone())).unwrap_err().code(),
            ErrorCode::UnknownContent
        );
    }
}

#[test]
fn checks_unknown_fields_on_unknown_node_frames() {
    let mut base = with_widget(article_with_wide_layout());
    base["nodes"][WIDGET]["frames"] =
        json!({ "wide": { "x": 0, "y": 0, "width": 10, "height": 10, "z": 0 } });
    let mut document = base.clone();
    document["nodes"][WIDGET]["frames"]["wide"]["blend"] = json!("multiply");

    assert_eq!(
        check(document, Some(base)).unwrap_err().code(),
        ErrorCode::UnknownContent
    );
}

#[test]
fn accepts_new_nodes_without_unknown_content() {
    let base = article();
    let mut document = with_widget(article());
    document["nodes"][WIDGET] = paragraph_node(&id(300), json!([]));

    assert!(Document::from_value(document.clone()).is_ok());
    assert!(check(document, Some(base)).is_ok());
}

#[test]
fn accepts_unknown_layout_modes_only_when_unchanged() {
    let mut base = article_with_wide_layout();
    base["nodes"][ARTICLE]["layouts"]["compact"] = json!({ "mode": "stack", "gap": 16 });
    let mut moved_frames = base.clone();
    moved_frames["nodes"][SHAPE]["frames"]["wide"]["x"] = json!(500);
    let mut changed_mode = base.clone();
    changed_mode["nodes"][ARTICLE]["layouts"]["compact"]["gap"] = json!(24);
    let mut other_breakpoint = base.clone();
    let compact = other_breakpoint["nodes"][ARTICLE]["layouts"]
        .as_object_mut()
        .unwrap()
        .remove("compact")
        .unwrap();
    other_breakpoint["nodes"][ARTICLE]["layouts"]["medium"] = compact;

    assert!(check(base.clone(), Some(base.clone())).is_ok());
    assert!(check(moved_frames, Some(base.clone())).is_ok());
    for document in [changed_mode, other_breakpoint] {
        let error = check(document, Some(base.clone())).unwrap_err();
        assert_eq!(error.code(), ErrorCode::UnknownContent);
        assert_eq!(error.location().unwrap().to_string(), ARTICLE);
    }
}

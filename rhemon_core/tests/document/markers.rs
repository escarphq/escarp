// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    Breakpoint, CanvasKey, Document, DocumentKind, ErrorCode, PassageRole, ValidationLevel,
};
use serde_json::{Value, json};

use crate::fixtures::*;

const REDACTED: &str = "00000000-0000-7000-8000-000000000300";
const REDACTED_SOURCE: &str = "00000000-0000-7000-8000-000000000301";
const GROUP: &str = "00000000-0000-7000-8000-000000000302";

fn redacted_frame() -> Value {
    json!({ "wide": { "x": 40, "y": 800, "width": 600, "height": 80, "z": 9 } })
}

fn with_redacted_node(mut document: Value) -> Value {
    document["nodes"][REDACTED] = json!({ "type": "redacted", "frames": redacted_frame() });
    document["nodes"][ARTICLE]["children"] =
        json!([TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE, REDACTED]);
    document
}

fn removed() -> Value {
    json!({ "type": "redaction" })
}

fn rejection_at(value: Value, level: ValidationLevel) -> ErrorCode {
    Document::from_value_with(value, DocumentKind::Article, level)
        .unwrap_err()
        .code()
}

#[test]
fn redacted_nodes_round_trip_in_free_layouts() {
    let document = with_redacted_node(article_with_wide_layout());

    assert_eq!(round_trip(document.clone()), document);
}

#[test]
fn redacted_nodes_round_trip_in_flow_layouts() {
    let mut document = with_redacted_node(article());
    document["nodes"][REDACTED] = json!({ "type": "redacted" });

    assert_eq!(round_trip(document.clone()), document);
}

#[test]
fn redacted_nodes_need_a_frame_in_free_layouts() {
    let mut document = with_redacted_node(article_with_wide_layout());
    document["nodes"][REDACTED] = json!({ "type": "redacted" });

    assert_eq!(rejection(document), ErrorCode::MissingFrame);
}

#[test]
fn redacted_nodes_reject_frames_without_a_layout() {
    let document = with_redacted_node(article());

    assert_eq!(rejection(document), ErrorCode::FrameWithoutLayout);
}

#[test]
fn redacted_nodes_reject_everything_but_id_and_frames() {
    let rejections = [
        ("note", json!("text"), ErrorCode::InvalidNode),
        ("content", json!([removed()]), ErrorCode::InvalidNode),
        ("children", json!([]), ErrorCode::InvalidChildren),
        (
            "layouts",
            json!({ "wide": { "mode": "free", "width": 600, "height": 400 } }),
            ErrorCode::InvalidLayout,
        ),
    ];
    for (field, value, code) in rejections {
        let mut document = with_redacted_node(article_with_wide_layout());
        document["nodes"][REDACTED][field] = value;

        assert_eq!(rejection(document), code, "{field}");
    }
}

#[test]
fn redacted_nodes_reject_extra_fields_in_frames() {
    let mut document = with_redacted_node(article_with_wide_layout());
    document["nodes"][REDACTED]["frames"]["wide"]["note"] = json!(true);

    assert_eq!(rejection(document), ErrorCode::InvalidFrame);
}

#[test]
fn redacted_nodes_count_as_placeable_for_canvas_heights() {
    let mut document = with_redacted_node(article_with_wide_layout());
    document["nodes"][REDACTED]["frames"]["wide"]["y"] = json!(2500);
    let key = CanvasKey {
        container: ARTICLE.parse().unwrap(),
        breakpoint: Breakpoint::Wide,
    };

    let heights = parse(document).canvas_heights();

    assert_eq!(heights.get(&key).copied(), Some(2580));
}

#[test]
fn redacted_nodes_stand_in_groups_and_sections() {
    let mut document = with_redacted_node(article());
    document["nodes"][REDACTED] = json!({ "type": "redacted" });
    document["nodes"][GROUP] = json!({
        "type": "group",
        "children": [id(400)],
        "layouts": { "wide": { "mode": "auto", "direction": "column", "gap": 8, "padding": 0, "align": "start" } }
    });
    document["nodes"][id(400)] = json!({ "type": "redacted" });
    document["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, HISTORY_TEXT, GROUP]);

    let serialized = round_trip(document.clone());

    assert_eq!(serialized, document);
}

#[test]
fn redacted_nodes_cannot_be_the_first_child_of_a_container() {
    let mut document = with_redacted_node(article());
    document["nodes"][REDACTED] = json!({ "type": "redacted" });
    document["nodes"][ARTICLE]["children"] =
        json!([REDACTED, TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE]);

    assert_eq!(rejection(document), ErrorCode::HeadingRequired);
}

#[test]
fn redacted_nodes_are_placeholders_in_the_reading_order_without_text() {
    let mut document = with_redacted_node(article());
    document["nodes"][REDACTED] = json!({ "type": "redacted" });
    let document = parse(document);

    assert!(
        document
            .reading_order()
            .any(|(id, _)| id.to_string() == REDACTED)
    );
    assert!(
        document
            .text_passages()
            .iter()
            .all(|passage| passage.text != "redacted")
    );
}

fn with_redactions(mut document: Value) -> Value {
    document["nodes"][HISTORY_HEADING]["content"] = json!([removed()]);
    document["nodes"][INTRO]["blocks"][0]["content"] = json!([
        { "type": "text", "text": "Kept " },
        removed()
    ]);
    document["nodes"][INTRO]["blocks"][1]["items"][0]["content"] = json!([removed()]);
    document["nodes"][FACTS]["entries"][0]["label"] = json!([removed()]);
    document["nodes"][FACTS]["entries"][0]["value"] = json!([removed()]);
    document["nodes"][FIGURE]["caption"] = json!([removed()]);
    document
}

#[test]
fn redaction_inlines_round_trip_in_every_inline_content() {
    let document = with_redactions(article());

    assert_eq!(round_trip(document.clone()), document);
}

#[test]
fn redaction_inlines_parse_at_every_validation_level() {
    let document = with_redactions(article());

    for level in [ValidationLevel::Publication, ValidationLevel::Draft] {
        let validated =
            Document::from_value_with(document.clone(), DocumentKind::Article, level).unwrap();

        assert!(validated.diagnostics.is_empty());
    }
}

#[test]
fn redaction_inlines_reject_other_fields() {
    let mut document = with_redactions(article());
    document["nodes"][HISTORY_HEADING]["content"][0]["reason"] = json!("legal");

    for level in [ValidationLevel::Publication, ValidationLevel::Draft] {
        assert_eq!(
            rejection_at(document.clone(), level),
            ErrorCode::InvalidText
        );
    }
}

#[test]
fn redaction_inlines_have_no_plain_text() {
    let document = parse(with_redactions(article()));
    let texts: Vec<String> = document
        .text_passages()
        .into_iter()
        .map(|passage| passage.text)
        .collect();

    assert!(texts.contains(&"Kept ".to_owned()));
    assert!(!texts.iter().any(|text| text.contains("History")));
    assert!(texts.iter().all(|text| !text.contains("redaction")));
}

#[test]
fn headings_made_only_of_a_redaction_parse_at_every_level() {
    let mut document = article();
    document["nodes"][TITLE]["content"] = json!([removed()]);

    for level in [ValidationLevel::Publication, ValidationLevel::Draft] {
        let validated =
            Document::from_value_with(document.clone(), DocumentKind::Article, level).unwrap();

        assert!(validated.diagnostics.is_empty());
        assert_eq!(validated.document.title_text(), "");
    }
}

#[test]
fn redaction_only_titles_are_not_text_passages() {
    let mut document = article();
    document["nodes"][TITLE]["content"] = json!([removed()]);
    let document = parse(document);

    assert!(
        document
            .text_passages()
            .iter()
            .all(|passage| passage.role != PassageRole::Title)
    );
}

fn with_redacted_source(mut document: Value) -> Value {
    document["sources"][REDACTED_SOURCE] = json!({ "redacted": true });
    document["nodes"][INTRO]["blocks"][0]["content"] = json!([
        { "type": "text", "text": "Cited" },
        { "type": "citation", "id": CITATION, "sources": [REDACTED_SOURCE] }
    ]);
    document
}

#[test]
fn redacted_sources_round_trip_and_citations_stay_valid() {
    let document = with_redacted_source(article());

    assert_eq!(round_trip(document.clone()), document);
    assert!(
        parse(document)
            .cited_sources()
            .iter()
            .any(|source| source.to_string() == REDACTED_SOURCE)
    );
}

#[test]
fn redacted_sources_parse_at_draft_level() {
    let document = with_redacted_source(article());

    let validated =
        Document::from_value_with(document, DocumentKind::Article, ValidationLevel::Draft).unwrap();

    assert!(
        validated
            .document
            .sources()
            .values()
            .any(|source| source.is_redacted())
    );
}

#[test]
fn redacted_sources_reject_other_fields() {
    for source in [
        json!({ "redacted": true, "note": "kept" }),
        json!({ "redacted": true, "csl": { "type": "book", "title": "Title" } }),
        json!({ "redacted": false }),
        json!({ "redacted": "yes" }),
    ] {
        let mut document = with_redacted_source(article());
        document["sources"][REDACTED_SOURCE] = source;

        assert_eq!(rejection(document), ErrorCode::InvalidSource);
    }
}

#[test]
fn sources_without_csl_and_without_the_marker_stay_invalid() {
    let mut document = with_redacted_source(article());
    document["sources"][REDACTED_SOURCE] = json!({});

    assert_eq!(rejection(document), ErrorCode::InvalidSource);
}

#[test]
fn marker_owners_list_nodes_elements_and_sources() {
    let mut document = with_redactions(with_redacted_source(article()));
    document["nodes"][REDACTED] = json!({ "type": "redacted" });
    document["nodes"][ARTICLE]["children"] =
        json!([TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE, REDACTED]);
    let owners: Vec<String> = parse(document)
        .marker_owners()
        .into_iter()
        .map(|id| id.to_string())
        .collect();

    let mut expected = vec![
        HISTORY_HEADING,
        PARAGRAPH,
        LIST_ITEM,
        FACT_ENTRY,
        FIGURE,
        REDACTED,
        REDACTED_SOURCE,
    ];
    expected.sort_unstable();
    assert_eq!(owners, expected);
}

#[test]
fn documents_without_markers_have_no_marker_owners() {
    assert!(parse(article_with_wide_layout()).marker_owners().is_empty());
}

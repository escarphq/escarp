// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{CURRENT_SCHEMA_VERSION, Document};
use serde_json::{Value, json};

use crate::fixtures::*;

fn with_unknown_node(mut document: Value) -> Value {
    document["nodes"][&id(100)] = json!({
        "type": "carousel",
        "children": [FIGURE, id(101)],
        "interval": 5,
        "settings": { "loop": true, "captions": ["a", "b"] }
    });
    document["nodes"][&id(101)] = json!({ "type": "slide", "children": [] });
    document["nodes"][ARTICLE]["children"] = json!([TITLE, INTRO, HISTORY, id(100), FACTS, SHAPE]);
    document
}

#[test]
fn round_trips_canonical_documents() {
    for document in [article(), article_with_wide_layout()] {
        assert_eq!(round_trip(document.clone()), document);
    }
}

#[test]
fn serializes_deterministically() {
    let document = parse(article_with_wide_layout());

    let first = serde_json::to_string(&document).unwrap();
    let second = serde_json::to_string(&parse(serde_json::from_str(&first).unwrap())).unwrap();

    assert_eq!(first, second);
}

#[test]
fn sorts_nodes_and_sources_by_id() {
    let serialized = serde_json::to_string(&parse(article())).unwrap();

    let positions: Vec<usize> = [ARTICLE, TITLE, INTRO, SHAPE]
        .iter()
        .map(|id| serialized.find(&format!("\"{id}\":{{")).unwrap())
        .collect();
    assert!(positions.is_sorted());
    let source_position = |id: &str| serialized.find(&format!("\"{id}\":{{\"csl\"")).unwrap();
    assert!(source_position(BOOK) < source_position(PAPER));
}

#[test]
fn writes_the_current_schema_version() {
    let serialized = round_trip(article());

    assert_eq!(serialized["schema"], json!(CURRENT_SCHEMA_VERSION));
}

#[test]
fn always_writes_sources() {
    let mut document = article();
    document["nodes"][INTRO] = paragraph_node(PARAGRAPH, json!([]));
    document["nodes"][HISTORY_TEXT] = paragraph_node(HISTORY_PARAGRAPH, json!([]));
    document.as_object_mut().unwrap().remove("sources");

    let serialized = round_trip(document);

    assert_eq!(serialized["sources"], json!({}));
}

#[test]
fn omits_empty_article_layouts() {
    let mut document = article();
    document["nodes"][ARTICLE]["layouts"] = json!({});

    let serialized = round_trip(document);

    assert_eq!(serialized, article());
}

#[test]
fn preserves_document_level_layouts_as_an_unknown_field() {
    let mut document = article();
    document["layouts"] = json!({ "wide": { "width": 1200, "height": 2400 } });

    let parsed = parse(document.clone());

    assert!(parsed.extra().contains_key("layouts"));
    assert_eq!(serde_json::to_value(parsed).unwrap(), document);
}

#[test]
fn preserves_unknown_layout_modes() {
    let mut document = article_with_wide_layout();
    document["nodes"][ARTICLE]["layouts"]["compact"] =
        json!({ "mode": "stack", "direction": "column", "gap": 16 });

    assert_eq!(round_trip(document.clone()), document);
}

#[test]
fn normalizes_optional_values() {
    let mut document = article_with_wide_layout();
    document["nodes"][SHAPE]["frames"]["wide"] =
        json!({ "x": 10.0, "y": 0.5, "width": 20, "height": 30, "rotation": 0, "z": 1 });
    document["nodes"][INTRO]["blocks"][0]["content"][0]["marks"] = json!([]);
    let figure = document["nodes"][FIGURE].as_object_mut().unwrap();
    figure.remove("alt");
    figure.remove("caption");
    figure.insert("decorative".to_owned(), json!(true));

    let serialized = round_trip(document);

    assert_eq!(
        serialized["nodes"][SHAPE]["frames"]["wide"],
        json!({ "x": 10, "y": 0.5, "width": 20, "height": 30, "z": 1 })
    );
    assert_eq!(
        serialized["nodes"][INTRO]["blocks"][0]["content"][0],
        json!({ "type": "text", "text": "Rhemon is an " })
    );
    assert_eq!(
        serialized["nodes"][FIGURE],
        json!({
            "type": "figure",
            "media": MEDIA,
            "alt": "",
            "decorative": true,
            "frames": { "wide": { "x": 40, "y": 400, "width": 600, "height": 80, "z": 4 } }
        })
    );
}

#[test]
fn preserves_non_zero_rotation() {
    let mut document = article_with_wide_layout();
    document["nodes"][SHAPE]["frames"]["wide"]["rotation"] = json!(-12.5);

    let serialized = round_trip(document);

    assert_eq!(
        serialized["nodes"][SHAPE]["frames"]["wide"]["rotation"],
        json!(-12.5)
    );
}

#[test]
fn preserves_unknown_document_fields() {
    let mut document = article();
    document["license"] = json!({ "content": "CC-BY-SA-4.0" });

    assert_eq!(round_trip(document.clone()), document);
}

#[test]
fn preserves_unknown_nodes() {
    let document = with_unknown_node(article());

    assert_eq!(round_trip(document.clone()), document);
}

#[test]
fn preserves_unknown_nodes_with_frames() {
    let mut document = with_unknown_node(article_with_wide_layout());
    document["nodes"][&id(100)]["frames"] = json!({
        "wide": { "x": 0, "y": 900, "width": 1200, "height": 400, "z": 3, "snap": "grid" }
    });

    assert_eq!(round_trip(document.clone()), document);
}

#[test]
fn preserves_unknown_fields_on_known_nodes() {
    let mut document = article_with_wide_layout();
    document["nodes"][ARTICLE]["theme"] = json!("dark");
    document["nodes"][HISTORY]["collapsed"] = json!(true);
    document["nodes"][TITLE]["anchor"] = json!("top");
    document["nodes"][INTRO]["columns"] = json!(2);
    document["nodes"][FIGURE]["focus"] = json!({ "x": 0.5, "y": 0.25 });
    document["nodes"][FACTS]["density"] = json!("compact");
    document["nodes"][SHAPE]["stroke"] = json!("#000000");
    document["nodes"][SHAPE]["frames"]["wide"]["opacity"] = json!(0.5);

    assert_eq!(round_trip(document.clone()), document);
}

#[test]
fn preserves_unknown_blocks_and_block_fields() {
    let mut document = article();
    let blocks = &mut document["nodes"][INTRO]["blocks"];
    blocks[0]["align"] = json!("center");
    blocks[1]["start"] = json!(3);
    blocks[1]["items"][0]["checked"] = json!(true);
    blocks
        .as_array_mut()
        .unwrap()
        .push(json!({ "type": "verse", "id": id(100), "text": "Knowledge" }));
    blocks
        .as_array_mut()
        .unwrap()
        .push(json!({ "type": "divider" }));

    assert_eq!(round_trip(document.clone()), document);
}

#[test]
fn preserves_unknown_inlines_marks_and_fields() {
    let mut document = article();
    let content = &mut document["nodes"][INTRO]["blocks"][0]["content"];
    content[0]["lang"] = json!("en");
    content[1]["marks"][0]["weight"] = json!(700);
    content[1]["marks"][1]["rel"] = json!("nofollow");
    content[1]["marks"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "type": "highlight", "color": "#ffff00" }));
    content[3]["prefix"] = json!("see");
    content
        .as_array_mut()
        .unwrap()
        .push(json!({ "type": "formula", "tex": "e^{i\\pi}+1=0" }));
    document["nodes"][FACTS]["entries"][0]["source"] = json!(BOOK);

    assert_eq!(round_trip(document.clone()), document);
}

#[test]
fn preserves_unknown_source_and_layout_fields() {
    let mut document = article_with_wide_layout();
    document["sources"][BOOK]["note"] = json!("checked");
    document["nodes"][ARTICLE]["layouts"]["wide"]["background"] = json!({ "color": "#ffffff" });

    assert_eq!(round_trip(document.clone()), document);
}

#[test]
fn stores_csl_items_as_given() {
    let document = parse(article());
    let book = document.sources().values().next().unwrap();

    assert_eq!(
        Value::Object(book.csl().unwrap().clone()),
        article()["sources"][BOOK]["csl"]
    );
}

#[test]
fn serializes_to_bytes_that_parse_again() {
    let bytes = serde_json::to_vec(&parse(with_unknown_node(article()))).unwrap();

    assert!(Document::from_slice(&bytes).is_ok());
}

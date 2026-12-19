// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    Document, ErrorCode,
    limits::{
        MAX_CSL_ITEM_BYTES, MAX_INLINE_ELEMENTS, MAX_MARKS_PER_RUN, MAX_NODES, MAX_SOURCES,
        MAX_TEXT_RUN_LENGTH,
    },
};
use serde_json::{Map, Value, json};

use crate::fixtures::*;

fn with_intro_content(content: Value) -> Value {
    let mut document = article();
    document["nodes"][INTRO] = paragraph_node(PARAGRAPH, content);
    document
}

fn with_run(run: Value) -> Value {
    with_intro_content(json!([run]))
}

fn with_marks(marks: Value) -> Value {
    with_run(json!({ "type": "text", "text": "marked", "marks": marks }))
}

fn with_node(id: &str, node: Value) -> Value {
    let mut document = article();
    document["nodes"][id] = node;
    document
}

fn with_frame(frame: Value) -> Value {
    let mut document = article_with_wide_layout();
    document["nodes"][SHAPE]["frames"]["wide"] = frame;
    document
}

fn with_layout(layout: Value) -> Value {
    let mut document = article();
    document["nodes"][ARTICLE]["layouts"] = json!({ "compact": layout });
    document
}

#[test]
fn reports_schema_version_problems() {
    let mut missing = article();
    missing.as_object_mut().unwrap().remove("schema");

    assert_eq!(rejection(missing), ErrorCode::InvalidSchemaVersion);
    for schema in [json!(0), json!(-1), json!("1"), json!(1.5), json!(null)] {
        let mut document = article();
        document["schema"] = schema;
        assert_eq!(rejection(document), ErrorCode::InvalidSchemaVersion);
    }
    for schema in [json!(2), json!(u64::MAX)] {
        let mut document = article();
        document["schema"] = schema;
        assert_eq!(rejection(document), ErrorCode::UnsupportedSchemaVersion);
    }
}

#[test]
fn rejects_newer_schemas_before_reading_their_content() {
    let document = json!({ "schema": 2, "root": "not an id", "nodes": [] });

    assert_eq!(rejection(document), ErrorCode::UnsupportedSchemaVersion);
}

#[test]
fn rejects_malformed_documents() {
    let mut missing_nodes = article();
    missing_nodes.as_object_mut().unwrap().remove("nodes");
    let mut nodes_array = article();
    nodes_array["nodes"] = json!([]);

    assert_eq!(rejection(json!([])), ErrorCode::InvalidDocument);
    assert_eq!(rejection(missing_nodes), ErrorCode::InvalidDocument);
    assert_eq!(rejection(nodes_array), ErrorCode::InvalidDocument);
    assert_eq!(
        Document::from_slice(b"{\"schema\": 1,").unwrap_err().code(),
        ErrorCode::InvalidDocument
    );
}

#[test]
fn parses_documents_from_json_bytes() {
    let bytes = serde_json::to_vec(&article()).unwrap();

    assert!(Document::from_slice(&bytes).is_ok());
}

#[test]
fn rejects_non_canonical_identifiers() {
    let uppercase = "0193A5C2-7B1E-7C3D-9F00-1A2B3C4D5E6F";
    let mut uppercase_root = article();
    uppercase_root["root"] = json!(uppercase);
    let mut simple_node_key = article();
    let intro = simple_node_key["nodes"]
        .as_object_mut()
        .unwrap()
        .remove(INTRO)
        .unwrap();
    simple_node_key["nodes"][INTRO.replace('-', "")] = intro;
    let mut braced_block = article();
    braced_block["nodes"][INTRO]["blocks"][0]["id"] = json!(format!("{{{PARAGRAPH}}}"));
    let mut numeric_media = article();
    numeric_media["nodes"][FIGURE]["media"] = json!(30);

    assert_eq!(rejection(uppercase_root), ErrorCode::InvalidId);
    assert_eq!(rejection(simple_node_key), ErrorCode::InvalidId);
    assert_eq!(rejection(braced_block), ErrorCode::InvalidId);
    assert_eq!(rejection(numeric_media), ErrorCode::InvalidId);
}

#[test]
fn shares_one_id_space_across_the_document() {
    let mut block_reuses_node = article();
    block_reuses_node["nodes"][INTRO]["blocks"][0]["id"] = json!(HISTORY);
    let mut item_reuses_block = article();
    item_reuses_block["nodes"][INTRO]["blocks"][1]["items"][0]["id"] = json!(PARAGRAPH);
    let mut citation_reuses_entry = article();
    citation_reuses_entry["nodes"][INTRO]["blocks"][0]["content"][3]["id"] = json!(FACT_ENTRY);
    let mut node_reuses_source = article();
    let shape = node_reuses_source["nodes"]
        .as_object_mut()
        .unwrap()
        .remove(SHAPE)
        .unwrap();
    node_reuses_source["nodes"][BOOK] = shape;
    node_reuses_source["nodes"][ARTICLE]["children"] =
        json!([TITLE, INTRO, HISTORY, FIGURE, FACTS, BOOK]);

    for document in [
        block_reuses_node,
        item_reuses_block,
        citation_reuses_entry,
        node_reuses_source,
    ] {
        assert_eq!(rejection(document), ErrorCode::DuplicateId);
    }
}

#[test]
fn allows_media_ids_to_repeat() {
    let mut document = article();
    document["nodes"][&id(100)] = json!({ "type": "figure", "media": MEDIA, "alt": "Again" });
    document["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, HISTORY_TEXT, id(100)]);

    assert!(Document::from_value(document).is_ok());
}

#[test]
fn rejects_invalid_text_runs() {
    for run in [
        json!({ "type": "text", "text": "" }),
        json!({ "type": "text", "text": "line\nbreak" }),
        json!({ "type": "text", "text": "nul\u{0}" }),
        json!({ "type": "text", "text": "c1\u{85}" }),
        json!({ "type": "text" }),
        json!({ "type": "text", "text": 5 }),
        json!({ "type": "text", "text": "marks", "marks": {} }),
        json!({ "text": "untyped" }),
        json!("plain"),
    ] {
        assert_eq!(rejection(with_run(run)), ErrorCode::InvalidText);
    }
}

#[test]
fn rejects_blank_headings() {
    for content in [
        json!([]),
        json!([{ "type": "text", "text": " \u{3000} " }]),
        json!([{ "type": "citation", "id": id(100), "sources": [BOOK] }]),
    ] {
        let document = with_node(TITLE, json!({ "type": "heading", "content": content }));
        assert_eq!(rejection(document), ErrorCode::InvalidText);
    }
}

#[test]
fn rejects_invalid_marks() {
    assert_eq!(
        rejection(with_marks(
            json!([{ "type": "strong" }, { "type": "strong" }])
        )),
        ErrorCode::InvalidMark
    );
    assert_eq!(
        rejection(with_marks(json!([{ "type": "link" }]))),
        ErrorCode::InvalidMark
    );
    assert_eq!(
        rejection(with_marks(json!([{ "type": 1 }]))),
        ErrorCode::InvalidMark
    );
    assert_eq!(
        rejection(with_marks(json!([
            { "type": "x-highlight" },
            { "type": "x-highlight", "color": "#ffff00" }
        ]))),
        ErrorCode::InvalidMark
    );
}

#[test]
fn rejects_unsafe_links() {
    for href in [
        "javascript:alert(1)",
        "data:text/html,hello",
        "/relative",
        "//example.org",
        "ftp://example.org",
    ] {
        let document = with_marks(json!([{ "type": "link", "href": href }]));
        assert_eq!(rejection(document), ErrorCode::InvalidLink, "{href}");
    }
}

#[test]
fn accepts_mailto_links() {
    let document = with_marks(json!([{ "type": "link", "href": "mailto:team@example.org" }]));

    assert!(Document::from_value(document).is_ok());
}

#[test]
fn rejects_invalid_citations() {
    let citation =
        |sources: Value| with_run(json!({ "type": "citation", "id": id(100), "sources": sources }));
    let mut blank_locator = citation(json!([BOOK]));
    blank_locator["nodes"][INTRO]["blocks"][0]["content"][0]["locator"] = json!(" ");

    assert_eq!(
        rejection(citation(json!([id(999)]))),
        ErrorCode::UnknownSource
    );
    assert_eq!(rejection(citation(json!([]))), ErrorCode::InvalidCitation);
    assert_eq!(
        rejection(citation(json!([BOOK, BOOK]))),
        ErrorCode::InvalidCitation
    );
    assert_eq!(rejection(citation(json!(BOOK))), ErrorCode::InvalidCitation);
    assert_eq!(rejection(citation(json!(["book"]))), ErrorCode::InvalidId);
    assert_eq!(rejection(blank_locator), ErrorCode::InvalidCitation);
}

#[test]
fn rejects_invalid_sources() {
    for source in [
        json!({}),
        json!({ "csl": "book" }),
        json!({ "csl": { "title": "Untyped" } }),
        json!({ "csl": { "type": "book" } }),
        json!({ "csl": { "type": "book", "title": " " } }),
        json!({ "csl": { "type": "book", "title": 5 } }),
        json!("book"),
    ] {
        let mut document = article();
        document["sources"][BOOK] = source;
        assert_eq!(rejection(document), ErrorCode::InvalidSource);
    }
    let mut sources_array = article();
    sources_array["sources"] = json!([]);
    assert_eq!(rejection(sources_array), ErrorCode::InvalidSource);
}

#[test]
fn limits_csl_item_size() {
    let mut document = article();
    document["sources"][BOOK]["csl"]["note"] = json!("x".repeat(MAX_CSL_ITEM_BYTES));

    assert_eq!(rejection(document), ErrorCode::LimitExceeded);
}

#[test]
fn validates_figures() {
    let figure = |fields: Value| {
        let mut node = json!({ "type": "figure", "media": MEDIA });
        node.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        with_node(FIGURE, node)
    };

    assert!(Document::from_value(figure(json!({ "decorative": true }))).is_ok());
    assert!(Document::from_value(figure(json!({ "decorative": true, "alt": "" }))).is_ok());
    for fields in [
        json!({}),
        json!({ "alt": "  " }),
        json!({ "alt": "Logo", "decorative": true }),
        json!({ "alt": "Logo", "decorative": "yes" }),
        json!({ "alt": "Line\nbreak" }),
        json!({ "alt": "Logo", "caption": "Logo" }),
    ] {
        assert_eq!(rejection(figure(fields)), ErrorCode::InvalidFigure);
    }
}

#[test]
fn validates_shapes() {
    let shape = |kind: &str, fill: &str| {
        with_node(
            SHAPE,
            json!({ "type": "shape", "shape": kind, "fill": fill }),
        )
    };

    assert!(Document::from_value(shape("ellipse", "#FF00FFAA")).is_ok());
    assert!(Document::from_value(shape("rectangle", "#a1b2c3")).is_ok());
    for (kind, fill) in [
        ("triangle", "#000000"),
        ("rectangle", "#fff"),
        ("rectangle", "red"),
        ("rectangle", "#gggggg"),
        ("rectangle", "#0000000"),
        ("rectangle", "000000"),
    ] {
        assert_eq!(rejection(shape(kind, fill)), ErrorCode::InvalidShape);
    }
}

#[test]
fn validates_text_and_facts_nodes() {
    for (id, node) in [
        (INTRO, json!({ "type": "text", "blocks": [] })),
        (INTRO, json!({ "type": "text", "blocks": 5 })),
        (INTRO, json!({ "type": "text" })),
        (
            INTRO,
            json!({ "type": "text", "blocks": [{ "type": "list", "id": LIST, "ordered": true, "items": [] }] }),
        ),
        (
            INTRO,
            json!({ "type": "text", "blocks": [{ "type": "list", "id": LIST, "items": [{ "id": LIST_ITEM, "content": [] }] }] }),
        ),
        (
            INTRO,
            json!({ "type": "text", "blocks": [{ "type": "paragraph", "id": PARAGRAPH }] }),
        ),
        (FACTS, json!({ "type": "facts", "entries": [] })),
        (
            FACTS,
            json!({ "type": "facts", "entries": [{ "id": FACT_ENTRY, "label": [] }] }),
        ),
        (INTRO, json!({ "blocks": [] })),
        (INTRO, json!([])),
    ] {
        assert_eq!(rejection(with_node(id, node)), ErrorCode::InvalidNode);
    }
}

#[test]
fn validates_frames() {
    for frame in [
        json!({ "x": 0, "y": 0, "width": 0, "height": 10, "z": 0 }),
        json!({ "x": 0, "y": 0, "width": 10, "height": -1, "z": 0 }),
        json!({ "x": 100_001, "y": 0, "width": 10, "height": 10, "z": 0 }),
        json!({ "x": 0, "y": 0, "width": 100_001, "height": 10, "z": 0 }),
        json!({ "x": 0, "y": 0, "width": 10, "height": 10, "z": 0, "rotation": 361 }),
        json!({ "x": 0, "y": 0, "width": 10, "height": 10, "z": 10_001 }),
        json!({ "x": 0, "y": 0, "width": 10, "height": 10, "z": 1.5 }),
        json!({ "x": "0", "y": 0, "width": 10, "height": 10, "z": 0 }),
        json!({ "x": 0, "y": 0, "width": 10, "height": 10 }),
        json!([]),
    ] {
        assert_eq!(rejection(with_frame(frame)), ErrorCode::InvalidFrame);
    }
    let mut unknown_breakpoint = article_with_wide_layout();
    unknown_breakpoint["nodes"][SHAPE]["frames"]["huge"] =
        json!({ "x": 0, "y": 0, "width": 10, "height": 10, "z": 0 });
    assert_eq!(rejection(unknown_breakpoint), ErrorCode::InvalidFrame);
}

#[test]
fn accepts_frames_at_their_limits() {
    let frame = json!({
        "x": -100_000, "y": 100_000, "width": 100_000, "height": 0.5,
        "rotation": -360, "z": -10_000
    });

    assert!(Document::from_value(with_frame(frame)).is_ok());
}

#[test]
fn validates_layouts() {
    for layout in [
        json!({ "mode": "free", "width": 319, "height": 100 }),
        json!({ "mode": "free", "width": 4001, "height": 100 }),
        json!({ "mode": "free", "width": 320, "height": 0 }),
        json!({ "mode": "free", "width": 320, "height": 100_001 }),
        json!({ "mode": "free", "width": 1200.0, "height": 100 }),
        json!({ "mode": "free", "width": 1200 }),
        json!({ "width": 1200, "height": 100 }),
        json!({ "mode": 1, "width": 1200, "height": 100 }),
        json!(1200),
    ] {
        assert_eq!(rejection(with_layout(layout)), ErrorCode::InvalidLayout);
    }
    let mut unknown_breakpoint = article();
    unknown_breakpoint["nodes"][ARTICLE]["layouts"] =
        json!({ "print": { "mode": "free", "width": 800, "height": 1000 } });
    assert_eq!(rejection(unknown_breakpoint), ErrorCode::InvalidLayout);
    let mut not_an_object = article();
    not_an_object["nodes"][ARTICLE]["layouts"] = json!([]);
    assert_eq!(rejection(not_an_object), ErrorCode::InvalidLayout);
    for (width, height) in [(320, 1), (4000, 100_000)] {
        let mut document = article_with_wide_layout();
        document["nodes"][ARTICLE]["layouts"]["wide"] =
            json!({ "mode": "free", "width": width, "height": height });
        assert!(Document::from_value(document).is_ok());
    }
    let unknown_mode = with_layout(json!({ "mode": "stack", "width": "anything" }));
    assert!(Document::from_value(unknown_mode).is_ok());
}

#[test]
fn limits_the_number_of_nodes() {
    let mut document = article();
    let nodes = document["nodes"].as_object_mut().unwrap();
    for number in 0..=MAX_NODES {
        nodes.insert(id(1_000 + u32::try_from(number).unwrap()), json!({}));
    }

    assert_eq!(rejection(document), ErrorCode::LimitExceeded);
}

#[test]
fn limits_the_number_of_sources() {
    let mut document = article();
    let sources: Map<String, Value> = (0..=MAX_SOURCES)
        .map(|number| {
            let source = json!({ "csl": { "type": "book", "title": "Book" } });
            (id(1_000 + u32::try_from(number).unwrap()), source)
        })
        .collect();
    document["sources"] = Value::Object(sources);

    assert_eq!(rejection(document), ErrorCode::LimitExceeded);
}

#[test]
fn limits_text_run_length() {
    let run = |length: usize| json!({ "type": "text", "text": "é".repeat(length) });

    assert!(Document::from_value(with_run(run(MAX_TEXT_RUN_LENGTH))).is_ok());
    assert_eq!(
        rejection(with_run(run(MAX_TEXT_RUN_LENGTH + 1))),
        ErrorCode::LimitExceeded
    );
}

#[test]
fn limits_inline_elements_per_content() {
    let content = vec![json!({ "type": "text", "text": "a" }); MAX_INLINE_ELEMENTS + 1];

    assert_eq!(
        rejection(with_intro_content(Value::Array(content))),
        ErrorCode::LimitExceeded
    );
}

#[test]
fn limits_marks_per_run() {
    let marks: Vec<Value> = (0..=MAX_MARKS_PER_RUN)
        .map(|number| json!({ "type": format!("x-mark-{number}") }))
        .collect();

    assert_eq!(
        rejection(with_marks(Value::Array(marks))),
        ErrorCode::LimitExceeded
    );
}

#[test]
fn reports_the_most_specific_location() {
    let mut document = article();
    document["nodes"][INTRO]["blocks"][1]["items"][0]["content"][0]["text"] = json!("");

    let error = Document::from_value(document).unwrap_err();

    assert_eq!(error.code(), ErrorCode::InvalidText);
    assert_eq!(error.location().unwrap().to_string(), LIST_ITEM);
    assert_eq!(error.code().as_str(), "invalid_text");
    assert_eq!(error.to_string(), "text runs must not be empty");
}

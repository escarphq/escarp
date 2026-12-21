// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    Document, DocumentError, DocumentKind, ErrorCode, ValidatedDocument, ValidationLevel,
};
use serde_json::{Value, json};

pub const ARTICLE: &str = "00000000-0000-7000-8000-000000000001";
pub const TITLE: &str = "00000000-0000-7000-8000-000000000002";
pub const INTRO: &str = "00000000-0000-7000-8000-000000000003";
pub const HISTORY: &str = "00000000-0000-7000-8000-000000000004";
pub const HISTORY_HEADING: &str = "00000000-0000-7000-8000-000000000005";
pub const HISTORY_TEXT: &str = "00000000-0000-7000-8000-000000000006";
pub const FIGURE: &str = "00000000-0000-7000-8000-000000000007";
pub const FACTS: &str = "00000000-0000-7000-8000-000000000008";
pub const SHAPE: &str = "00000000-0000-7000-8000-000000000009";
pub const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000010";
pub const LIST: &str = "00000000-0000-7000-8000-000000000011";
pub const LIST_ITEM: &str = "00000000-0000-7000-8000-000000000012";
pub const CITATION: &str = "00000000-0000-7000-8000-000000000013";
pub const HISTORY_PARAGRAPH: &str = "00000000-0000-7000-8000-000000000014";
pub const HISTORY_CITATION: &str = "00000000-0000-7000-8000-000000000015";
pub const FACT_ENTRY: &str = "00000000-0000-7000-8000-000000000016";
pub const BOOK: &str = "00000000-0000-7000-8000-000000000020";
pub const PAPER: &str = "00000000-0000-7000-8000-000000000021";
pub const MEDIA: &str = "00000000-0000-7000-8000-000000000030";

pub const PLACEABLE_NODES: [&str; 7] = [
    TITLE,
    INTRO,
    HISTORY_HEADING,
    HISTORY_TEXT,
    FIGURE,
    FACTS,
    SHAPE,
];

pub fn article() -> Value {
    json!({
        "schema": 1,
        "root": ARTICLE,
        "nodes": {
            ARTICLE: {
                "type": "article",
                "children": [TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE]
            },
            TITLE: heading("Rhemon"),
            INTRO: {
                "type": "text",
                "blocks": [
                    {
                        "type": "paragraph",
                        "id": PARAGRAPH,
                        "content": [
                            { "type": "text", "text": "Rhemon is an " },
                            {
                                "type": "text",
                                "text": "open",
                                "marks": [
                                    { "type": "strong" },
                                    { "type": "link", "href": "https://example.org/open" }
                                ]
                            },
                            { "type": "text", "text": " encyclopedia." },
                            { "type": "citation", "id": CITATION, "sources": [PAPER] }
                        ]
                    },
                    {
                        "type": "list",
                        "id": LIST,
                        "ordered": false,
                        "items": [
                            { "id": LIST_ITEM, "content": [{ "type": "text", "text": "Free" }] }
                        ]
                    }
                ]
            },
            HISTORY: { "type": "section", "children": [HISTORY_HEADING, HISTORY_TEXT] },
            HISTORY_HEADING: heading("History"),
            HISTORY_TEXT: {
                "type": "text",
                "blocks": [
                    {
                        "type": "paragraph",
                        "id": HISTORY_PARAGRAPH,
                        "content": [
                            { "type": "text", "text": "Founded in 2026." },
                            {
                                "type": "citation",
                                "id": HISTORY_CITATION,
                                "sources": [BOOK, PAPER],
                                "locator": "p. 12"
                            }
                        ]
                    }
                ]
            },
            FIGURE: {
                "type": "figure",
                "media": MEDIA,
                "alt": "The Rhemon logo",
                "caption": [{ "type": "text", "text": "Logo" }]
            },
            FACTS: {
                "type": "facts",
                "entries": [
                    {
                        "id": FACT_ENTRY,
                        "label": [{ "type": "text", "text": "License" }],
                        "value": [{ "type": "text", "text": "AGPL-3.0-only" }]
                    }
                ]
            },
            SHAPE: { "type": "shape", "shape": "rectangle", "fill": "#336699" }
        },
        "sources": {
            BOOK: {
                "csl": {
                    "type": "book",
                    "title": "A History of Rhemon",
                    "author": [{ "family": "Doe", "given": "Jane" }],
                    "issued": { "date-parts": [[2026]] }
                }
            },
            PAPER: { "csl": { "type": "article-journal", "title": "Open Knowledge" } }
        }
    })
}

pub fn article_with_wide_layout() -> Value {
    let mut document = article();
    document["nodes"][ARTICLE]["layouts"] =
        json!({ "wide": { "mode": "free", "width": 1200, "height": 2400 } });
    for (index, id) in PLACEABLE_NODES.iter().enumerate() {
        document["nodes"][id]["frames"] = json!({
            "wide": { "x": 40, "y": 100 * index, "width": 600, "height": 80, "z": index }
        });
    }
    document
}

pub fn heading(text: &str) -> Value {
    json!({ "type": "heading", "content": [{ "type": "text", "text": text }] })
}

pub fn paragraph_node(paragraph: &str, content: Value) -> Value {
    json!({
        "type": "text",
        "blocks": [{ "type": "paragraph", "id": paragraph, "content": content }]
    })
}

pub fn id(number: u32) -> String {
    format!("00000000-0000-7000-8000-{number:012x}")
}

pub fn parse(value: Value) -> Document {
    Document::from_value(value).unwrap()
}

pub fn rejection(value: Value) -> ErrorCode {
    Document::from_value(value).unwrap_err().code()
}

pub fn round_trip(value: Value) -> Value {
    serde_json::to_value(parse(value)).unwrap()
}

pub fn with_element(mut document: Value, id: &str, node: Value) -> Value {
    document["nodes"][id] = node;
    document["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(id));
    document
}

pub fn text_of(value: &str) -> Value {
    json!([{ "type": "text", "text": value }])
}

fn parse_draft(value: Value) -> Result<ValidatedDocument, DocumentError> {
    Document::from_value_with(value, DocumentKind::Article, ValidationLevel::Draft)
}

pub fn assert_rejected(document: Value, code: ErrorCode) {
    assert_eq!(rejection(document.clone()), code);
    assert_eq!(parse_draft(document).unwrap_err().code(), code);
}

pub fn assert_deferred(document: Value, code: ErrorCode, location: &str) {
    assert_eq!(rejection(document.clone()), code);
    let diagnostics = parse_draft(document).unwrap().diagnostics;
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, code);
    assert_eq!(diagnostics[0].location.unwrap().to_string(), location);
}

pub fn assert_unknown_content_needs_base(document: Value, base: Value) {
    assert_eq!(round_trip(document.clone()), document);
    let extended = parse(document);
    let error = extended
        .check_unknown_content(Some(&parse(base)))
        .unwrap_err();
    assert_eq!(error.code(), ErrorCode::UnknownContent);
    extended.check_unknown_content(Some(&extended)).unwrap();
}

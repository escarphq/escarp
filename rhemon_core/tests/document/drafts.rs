// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    Diagnostic, Document, DocumentKind, ErrorCode, Id, ValidatedDocument, ValidationLevel,
    limits::MAX_DIAGNOSTICS,
};
use serde_json::{Value, json};

use crate::fixtures::*;

fn draft(value: Value) -> ValidatedDocument {
    Document::from_value_with(value, DocumentKind::Article, ValidationLevel::Draft).unwrap()
}

fn draft_rejection(value: Value) -> ErrorCode {
    Document::from_value_with(value, DocumentKind::Article, ValidationLevel::Draft)
        .unwrap_err()
        .code()
}

fn diagnostic(code: ErrorCode, location: &str) -> Diagnostic {
    Diagnostic {
        code,
        location: Some(location.parse::<Id>().unwrap()),
    }
}

fn unfinished_article() -> Value {
    let mut document = article();
    document["nodes"][TITLE]["content"] = json!([]);
    document["nodes"][HISTORY_HEADING]["content"] = json!([{ "type": "text", "text": "  " }]);
    document["nodes"][FIGURE]["alt"] = json!("");
    document["nodes"][FACTS]["entries"] = json!([]);
    document["nodes"][INTRO]["blocks"][0]["content"][3]["sources"] = json!([id(900)]);
    document
}

#[test]
fn reports_unfinished_content_in_reading_order() {
    let validated = draft(unfinished_article());

    assert_eq!(
        validated.diagnostics,
        vec![
            diagnostic(ErrorCode::InvalidText, TITLE),
            diagnostic(ErrorCode::UnknownSource, CITATION),
            diagnostic(ErrorCode::InvalidText, HISTORY_HEADING),
            diagnostic(ErrorCode::InvalidFigure, FIGURE),
            diagnostic(ErrorCode::InvalidNode, FACTS),
        ]
    );
    assert!(!validated.diagnostics_truncated);
}

#[test]
fn publication_rejects_what_drafts_report() {
    let cases = [
        (
            TITLE,
            json!({ "type": "heading", "content": [] }),
            ErrorCode::InvalidText,
        ),
        (
            FIGURE,
            json!({ "type": "figure", "media": MEDIA, "alt": " " }),
            ErrorCode::InvalidFigure,
        ),
        (
            FACTS,
            json!({ "type": "facts", "entries": [] }),
            ErrorCode::InvalidNode,
        ),
        (
            INTRO,
            paragraph_node(
                PARAGRAPH,
                json!([{ "type": "citation", "id": id(100), "sources": [id(900)] }]),
            ),
            ErrorCode::UnknownSource,
        ),
    ];
    for (node, value, code) in cases {
        let mut document = article();
        document["nodes"][node] = value;

        assert_eq!(rejection(document.clone()), code);
        assert_eq!(
            Document::from_value_with(
                document.clone(),
                DocumentKind::Article,
                ValidationLevel::Publication
            )
            .unwrap_err()
            .code(),
            code
        );
        assert_eq!(draft(document).diagnostics.len(), 1);
    }
}

#[test]
fn keeps_unfinished_content_unchanged() {
    let document = unfinished_article();
    let validated = draft(document.clone());

    let serialized = serde_json::to_value(&validated.document).unwrap();
    assert_eq!(
        serialized["nodes"][TITLE],
        json!({ "type": "heading", "content": [] })
    );
    assert_eq!(serialized["nodes"][FIGURE]["alt"], json!(""));
    assert_eq!(serialized["nodes"][FACTS]["entries"], json!([]));
    assert_eq!(
        serialized["nodes"][INTRO]["blocks"][0]["content"][3]["sources"],
        json!([id(900)])
    );
    assert_eq!(draft(serialized).diagnostics, validated.diagnostics);
}

#[test]
fn reports_each_problem_once() {
    let mut document = article();
    document["nodes"][INTRO] = paragraph_node(
        PARAGRAPH,
        json!([{ "type": "citation", "id": id(100), "sources": [id(900), id(901)] }]),
    );

    assert_eq!(
        draft(document).diagnostics,
        vec![diagnostic(ErrorCode::UnknownSource, &id(100))]
    );
}

#[test]
fn finished_documents_have_no_diagnostics() {
    let validated = draft(article());

    assert!(validated.diagnostics.is_empty());
    assert_eq!(validated.document, parse(article()));
}

#[test]
fn caps_the_number_of_diagnostics() {
    let mut document = article();
    let count = MAX_DIAGNOSTICS as u32 + 5;
    let headings: Vec<String> = (0..count).map(|index| id(1000 + index)).collect();
    for heading in &headings {
        document["nodes"][heading] = json!({ "type": "heading", "content": [] });
    }
    let sections: Vec<String> = (0..count).map(|index| id(5000 + index)).collect();
    for (section, heading) in sections.iter().zip(&headings) {
        document["nodes"][section] = json!({ "type": "section", "children": [heading] });
    }
    let children = document["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap();
    children.extend(sections.iter().map(|section| json!(section)));

    let validated = draft(document);

    assert_eq!(validated.diagnostics.len(), MAX_DIAGNOSTICS);
    assert!(validated.diagnostics_truncated);
    assert_eq!(
        validated.diagnostics.first(),
        Some(&diagnostic(ErrorCode::InvalidText, &headings[0]))
    );
    assert_eq!(
        validated.diagnostics.last(),
        Some(&diagnostic(
            ErrorCode::InvalidText,
            &headings[MAX_DIAGNOSTICS - 1]
        ))
    );
}

#[test]
fn drafts_keep_every_other_rule() {
    let mut duplicate = article();
    duplicate["nodes"][INTRO]["blocks"][0]["content"][3]["id"] = json!(FACT_ENTRY);
    assert_eq!(draft_rejection(duplicate), ErrorCode::DuplicateId);

    let mut empty_run = article();
    empty_run["nodes"][TITLE]["content"] = json!([{ "type": "text", "text": "" }]);
    assert_eq!(draft_rejection(empty_run), ErrorCode::InvalidText);

    let mut decorative_with_alt = article();
    decorative_with_alt["nodes"][FIGURE]["decorative"] = json!(true);
    assert_eq!(
        draft_rejection(decorative_with_alt),
        ErrorCode::InvalidFigure
    );

    let mut missing_heading = unfinished_article();
    missing_heading["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .remove(0);
    missing_heading["nodes"]
        .as_object_mut()
        .unwrap()
        .remove(TITLE);
    assert_eq!(draft_rejection(missing_heading), ErrorCode::HeadingRequired);

    let mut repeated_source = article();
    repeated_source["nodes"][INTRO]["blocks"][0]["content"][3]["sources"] =
        json!([id(900), id(900)]);
    assert_eq!(draft_rejection(repeated_source), ErrorCode::InvalidCitation);
}

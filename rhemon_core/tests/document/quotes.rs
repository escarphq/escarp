// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{DraftStep, ErrorCode, PassageRole, remap_ids};
use serde_json::{Value, json};

use crate::{
    fixtures::*,
    redaction::{assert_secret_gone, redacted},
    redaction_drafts::{Setup, serialized},
    remap::{id_of, mapping_of},
};

const QUOTE: &str = "00000000-0000-7000-8000-000000000f00";
const QUOTE_CITATION: &str = "00000000-0000-7000-8000-000000000f01";
const ATTRIBUTION_CITATION: &str = "00000000-0000-7000-8000-000000000f02";
const SECRET: &str = "a quoted secret";

fn quote() -> Value {
    json!({
        "type": "quote",
        "id": QUOTE,
        "content": [
            { "type": "text", "text": SECRET },
            { "type": "citation", "id": QUOTE_CITATION, "sources": [BOOK] }
        ],
        "attribution": [
            { "type": "text", "text": "Jane Doe" },
            { "type": "citation", "id": ATTRIBUTION_CITATION, "sources": [PAPER] }
        ]
    })
}

fn with_quote(quote: Value) -> Value {
    let mut document = article();
    document["nodes"][INTRO]["blocks"]
        .as_array_mut()
        .unwrap()
        .push(quote);
    document
}

fn changed(change: impl FnOnce(&mut Value)) -> Value {
    let mut quote = quote();
    change(&mut quote);
    with_quote(quote)
}

#[test]
fn round_trips_quotes_and_omits_empty_attributions() {
    let document = with_quote(quote());
    assert_eq!(round_trip(document.clone()), document);

    let without = round_trip(changed(|quote| quote["attribution"] = json!([])));
    assert!(
        without["nodes"][INTRO]["blocks"][2]
            .get("attribution")
            .is_none()
    );
}

#[test]
fn rejects_invalid_quotes() {
    assert_rejected(
        changed(|quote| quote["content"] = json!("text")),
        ErrorCode::InvalidNode,
    );
    assert_rejected(
        changed(|quote| quote["attribution"] = json!("Jane")),
        ErrorCode::InvalidNode,
    );
    assert_rejected(
        changed(|quote| quote["id"] = json!(PARAGRAPH)),
        ErrorCode::DuplicateId,
    );
}

#[test]
fn unknown_fields_and_inlines_of_quotes_need_a_base() {
    for document in [
        changed(|quote| quote["mood"] = json!("solemn")),
        changed(|quote| quote["content"] = json!([{ "type": "widget" }])),
        changed(|quote| quote["attribution"] = json!([{ "type": "widget" }])),
    ] {
        let parsed = parse(document.clone());
        assert_eq!(
            parsed
                .check_unknown_content(Some(&parse(with_quote(quote()))))
                .unwrap_err()
                .code(),
            ErrorCode::UnknownContent
        );
        assert!(parsed.check_unknown_content(Some(&parsed)).is_ok());
    }
}

#[test]
fn quotes_and_attributions_are_searchable_and_cite_sources() {
    let document = parse(with_quote(quote()));
    let passages: Vec<_> = document
        .text_passages()
        .into_iter()
        .filter(|passage| passage.role == PassageRole::Body)
        .map(|passage| passage.text)
        .collect();
    assert!(passages.contains(&SECRET.to_owned()));
    assert!(passages.contains(&"Jane Doe".to_owned()));
    assert_eq!(document.cited_sources(), [id_of(PAPER), id_of(BOOK)]);
}

#[test]
fn redacted_quotes_become_marked_paragraphs() {
    let outcome = redacted(with_quote(quote()), &[QUOTE]);
    assert_secret_gone(&outcome, SECRET);
    assert_secret_gone(&outcome, "Jane Doe");
    assert_eq!(
        outcome.node(INTRO)["blocks"][2],
        json!({
            "type": "paragraph",
            "id": outcome.fresh(QUOTE),
            "content": [{ "type": "redaction" }]
        })
    );
}

#[test]
fn citations_inside_quotes_are_redacted_in_place() {
    let outcome = redacted(with_quote(quote()), &[QUOTE_CITATION, ATTRIBUTION_CITATION]);
    let block = &outcome.node(INTRO)["blocks"][2];
    assert_eq!(block["type"], "quote");
    assert_eq!(block["content"][1], json!({ "type": "redaction" }));
    assert_eq!(block["attribution"][1], json!({ "type": "redaction" }));
}

#[test]
fn remapping_reaches_quotes_and_both_of_their_contents() {
    let mapping = mapping_of(&parse(with_quote(quote())));
    let remapped = remap_ids(&with_quote(quote()), &mapping).to_string();
    for id in [QUOTE, QUOTE_CITATION, ATTRIBUTION_CITATION] {
        assert!(!remapped.contains(id), "{id}");
    }
}

#[test]
fn drafts_take_over_redacted_quotes_even_after_a_change_of_type() {
    let setup = Setup::redacting(with_quote(quote()), &[QUOTE]);
    let as_paragraph = changed(|quote| {
        *quote = json!({ "type": "paragraph", "id": QUOTE, "content": text_of(SECRET) });
    });
    for draft in [with_quote(quote()), as_paragraph] {
        let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);
        assert_eq!(rewrite.step, DraftStep::ElementWise);
        assert!(!serialized(&rewrite).contains(SECRET));
        assert!(rewrite.marker_owners.contains(&setup.fresh(QUOTE)));
    }

    let paragraph = Setup::redacting(article(), &[PARAGRAPH]);
    let mut draft = article();
    draft["nodes"][INTRO]["blocks"][0] = json!({
        "type": "quote", "id": PARAGRAPH, "content": text_of(SECRET), "attribution": text_of("Me")
    });
    let rewrite = paragraph.rewrite(&draft, DraftStep::ElementWise);
    assert!(!serialized(&rewrite).contains(SECRET));
}

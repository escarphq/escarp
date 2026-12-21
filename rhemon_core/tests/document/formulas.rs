// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{ErrorCode, PassageRole};
use serde_json::{Value, json};

use crate::{
    fixtures::*,
    redaction::{assert_secret_gone, ids, redacted},
};

const FORMULA: &str = "00000000-0000-7000-8000-000000000e00";
const FORMULA_CITATION: &str = "00000000-0000-7000-8000-000000000e01";

fn formula() -> Value {
    json!({
        "type": "formula",
        "tex": "E = m c^2 \\\\\nF = m a",
        "alt": "Energy and force",
        "caption": [
            { "type": "text", "text": "Physics" },
            { "type": "citation", "id": FORMULA_CITATION, "sources": [PAPER] }
        ]
    })
}

fn with_formula(formula: Value) -> Value {
    with_element(article(), FORMULA, formula)
}

fn changed(change: impl FnOnce(&mut Value)) -> Value {
    let mut formula = formula();
    change(&mut formula);
    with_formula(formula)
}

fn with_title(content: Value) -> Value {
    let mut document = article();
    document["nodes"][TITLE]["content"] = content;
    document
}

fn with_math(fields: Value) -> Value {
    let mut math = json!({ "type": "math", "tex": "x^2" });
    math.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    with_title(json!([{ "type": "text", "text": "The curve " }, math]))
}

fn formula_passages(document: Value) -> Vec<(PassageRole, String)> {
    parse(document)
        .text_passages()
        .into_iter()
        .skip(8)
        .map(|passage| (passage.role, passage.text))
        .collect()
}

#[test]
fn round_trips_formulas_in_canonical_form() {
    for document in [
        with_formula(formula()),
        with_math(json!({ "alt": "x squared" })),
    ] {
        assert_eq!(round_trip(document.clone()), document);
    }

    let block = round_trip(changed(|formula| {
        formula["alt"] = json!("");
        formula["caption"] = json!([]);
    }));
    assert_eq!(
        block["nodes"][FORMULA],
        json!({ "type": "formula", "tex": formula()["tex"] })
    );
    assert_eq!(
        round_trip(with_math(json!({ "alt": "" }))),
        with_math(json!({}))
    );
}

#[test]
fn rejects_invalid_formulas() {
    let changes: [fn(&mut Value); 4] = [
        |formula| formula["tex"] = json!(null),
        |formula| formula["tex"] = json!("a\tb"),
        |formula| formula["alt"] = json!(" "),
        |formula| formula["alt"] = json!("line\nbreak"),
    ];
    for change in changes {
        assert_rejected(changed(change), ErrorCode::InvalidFormula);
    }
    for fields in [
        json!({ "tex": " " }),
        json!({ "tex": "a\nb" }),
        json!({ "tex": 5 }),
        json!({ "alt": " " }),
    ] {
        assert_rejected(with_math(fields), ErrorCode::InvalidFormula);
    }
    for document in [
        changed(|formula| formula["tex"] = json!("x".repeat(5_001))),
        with_math(json!({ "tex": "x".repeat(2_001) })),
        with_math(json!({ "alt": "x".repeat(2_001) })),
    ] {
        assert_rejected(document, ErrorCode::LimitExceeded);
    }
}

#[test]
fn defers_blank_formulas_in_drafts() {
    assert_deferred(
        changed(|formula| formula["tex"] = json!(" \n")),
        ErrorCode::InvalidFormula,
        FORMULA,
    );
}

#[test]
fn accepts_unknown_formula_fields_only_from_the_base() {
    assert_unknown_content_needs_base(
        changed(|formula| formula["numbered"] = json!(true)),
        with_formula(formula()),
    );
    assert_unknown_content_needs_base(with_math(json!({ "display": true })), with_math(json!({})));
}

#[test]
fn titles_contain_the_text_of_their_formulas() {
    assert_eq!(parse(with_math(json!({}))).title_text(), "The curve x^2");
    assert_eq!(
        parse(with_math(json!({ "alt": "x squared" }))).title_text(),
        "The curve x squared"
    );
    assert_eq!(
        parse(with_title(json!([{ "type": "math", "tex": "\\pi" }]))).title_text(),
        "\\pi"
    );
}

#[test]
fn reads_the_description_or_else_the_notation() {
    assert_eq!(
        formula_passages(with_formula(formula())),
        [
            (PassageRole::AlternativeText, "Energy and force".to_owned()),
            (PassageRole::Body, "Physics".to_owned()),
        ]
    );
    assert_eq!(
        formula_passages(with_formula(json!({ "type": "formula", "tex": "a+b" }))),
        [(PassageRole::Body, "a+b".to_owned())]
    );
}

#[test]
fn formulas_are_redacted_as_a_whole_or_by_their_citations() {
    let whole = redacted(with_formula(formula()), &[FORMULA]);
    assert_eq!(whole.node(FORMULA), &json!({ "type": "redacted" }));
    assert_eq!(whole.plan.retired, ids(&[FORMULA, FORMULA_CITATION]));
    assert_secret_gone(&whole, "Energy and force");

    let citation = redacted(with_formula(formula()), &[FORMULA_CITATION]);
    let mut expected = formula();
    expected["caption"][1] = json!({ "type": "redaction" });
    assert_eq!(citation.node(FORMULA), &expected);
}

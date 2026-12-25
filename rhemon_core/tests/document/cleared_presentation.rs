// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    ClearedField, Id, IdMapping, RedactionPlan, RedactionTargets, redact_with_cleared,
};
use serde_json::{Value, json};

use crate::{fixtures::*, redaction::ids, remap::id_of};

const DETACHED: &str = "00000000-0000-7000-8000-000000000e10";
const KEPT: &str = "00000000-0000-7000-8000-000000000e11";
const UNRELATED: &str = "00000000-0000-7000-8000-000000000e12";
const NAMED: [&str; 8] = [
    TITLE,
    INTRO,
    HISTORY,
    HISTORY_HEADING,
    HISTORY_TEXT,
    FIGURE,
    FACTS,
    SHAPE,
];

fn connector(from: &str, to: &str, alt: &str) -> Value {
    json!({
        "type": "connector",
        "from": { "node": from, "anchor": "edge" },
        "to": { "node": to },
        "stroke": { "color": "#112233", "width": 2 },
        "alt": alt,
        "name": format!("{alt} label")
    })
}

fn presented_article() -> Value {
    let mut document = article_with_wide_layout();
    for id in NAMED {
        document["nodes"][id]["name"] = json!(format!("Layer {id}"));
    }
    let document = with_element(
        document,
        DETACHED,
        connector(HISTORY_TEXT, FACTS, "Founding relation"),
    );
    let document = with_element(document, KEPT, connector(INTRO, SHAPE, "Intro relation"));
    with_element(
        document,
        UNRELATED,
        connector(FIGURE, FACTS, "Figure relation"),
    )
}

fn cleared_by_comparison(
    before: &Value,
    after: &Value,
    retired: &BTreeSet<Id>,
) -> BTreeSet<(Id, ClearedField)> {
    let mut cleared = BTreeSet::new();
    for (key, node) in before["nodes"].as_object().unwrap() {
        let id = id_of(key);
        if retired.contains(&id) {
            continue;
        }
        let kept = &after["nodes"][key];
        if node.get("name").is_some() && kept.get("name") != node.get("name") {
            cleared.insert((id, ClearedField::Name));
        }
        let description = |node: &Value| {
            (
                node.get("alt").cloned(),
                node["from"].get("anchor").cloned(),
            )
        };
        if node["type"] == "connector" && description(kept) != description(node) {
            cleared.insert((id, ClearedField::Description));
        }
    }
    cleared
}

#[test]
fn reports_exactly_the_names_and_descriptions_the_rewrite_clears() {
    let source = presented_article();
    let document = parse(source.clone());
    let targets = RedactionTargets::Elements(ids(&[HISTORY_PARAGRAPH, CITATION]));
    let plan = RedactionPlan::new(&document, &targets).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());

    let (redacted, cleared) = redact_with_cleared(&document, &targets, &mapping).unwrap();

    let after = serde_json::to_value(&redacted).unwrap();
    let expected = cleared_by_comparison(&source, &after, &plan.retired);
    assert_eq!(cleared.outside(&plan.retired), expected);
    assert!(expected.contains(&(id_of(DETACHED), ClearedField::Description)));
    assert!(expected.contains(&(id_of(KEPT), ClearedField::Name)));
    assert!(!expected.contains(&(id_of(KEPT), ClearedField::Description)));
    assert!(!expected.iter().any(|(id, _)| *id == id_of(UNRELATED)));
}

#[test]
fn records_the_names_of_unnamed_ancestors() {
    let document = parse(presented_article());
    let targets = RedactionTargets::Elements(ids(&[HISTORY_PARAGRAPH]));
    let plan = RedactionPlan::new(&document, &targets).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());

    let (_, cleared) = redact_with_cleared(&document, &targets, &mapping).unwrap();

    let cleared = cleared.outside(&plan.retired);
    assert!(cleared.contains(&(id_of(HISTORY_TEXT), ClearedField::Name)));
    assert!(cleared.contains(&(id_of(HISTORY), ClearedField::Name)));
    assert!(!cleared.contains(&(id_of(INTRO), ClearedField::Name)));
    assert!(!cleared.contains(&(id_of(TITLE), ClearedField::Name)));
}

fn head_and_variant(change: impl FnOnce(&mut Value)) -> (Value, Value) {
    let head = presented_article();
    let mut variant = head.clone();
    change(&mut variant);
    (head, variant)
}

fn reintroduces(head: Option<Value>, document: Value, id: &str, field: ClearedField) -> bool {
    let head = head.map(parse);
    parse(document).reintroduces_presentation(head.as_ref(), &BTreeSet::from([(id_of(id), field)]))
}

#[test]
fn accepts_the_values_of_the_head_and_documents_without_the_field() {
    let (head, unchanged) = head_and_variant(|_| {});
    assert!(!reintroduces(
        Some(head.clone()),
        unchanged.clone(),
        INTRO,
        ClearedField::Name
    ));
    assert!(!reintroduces(
        Some(head.clone()),
        unchanged,
        DETACHED,
        ClearedField::Description
    ));

    let (head, unnamed) = head_and_variant(|document| {
        document["nodes"][INTRO]
            .as_object_mut()
            .unwrap()
            .remove("name");
        document["nodes"][DETACHED]["alt"] = json!("");
        document["nodes"][DETACHED]["from"] = json!({ "node": HISTORY_TEXT });
    });
    assert!(!reintroduces(
        Some(head.clone()),
        unnamed.clone(),
        INTRO,
        ClearedField::Name
    ));
    assert!(!reintroduces(
        Some(head),
        unnamed,
        DETACHED,
        ClearedField::Description
    ));
}

#[test]
fn rejects_values_that_differ_from_the_head() {
    let (head, renamed) = head_and_variant(|document| {
        document["nodes"][INTRO]["name"] = json!("Earlier layer");
    });
    assert!(reintroduces(Some(head), renamed, INTRO, ClearedField::Name));

    let (mut head, named) = head_and_variant(|_| {});
    head["nodes"][INTRO].as_object_mut().unwrap().remove("name");
    assert!(reintroduces(
        Some(head),
        named.clone(),
        INTRO,
        ClearedField::Name
    ));
    assert!(reintroduces(None, named, INTRO, ClearedField::Name));

    let (head, described) = head_and_variant(|document| {
        document["nodes"][DETACHED]["alt"] = json!("Earlier relation");
    });
    assert!(reintroduces(
        Some(head),
        described,
        DETACHED,
        ClearedField::Description
    ));

    let (head, anchored) = head_and_variant(|document| {
        document["nodes"][DETACHED]["from"]["anchor"] = json!("centre");
    });
    assert!(reintroduces(
        Some(head),
        anchored,
        DETACHED,
        ClearedField::Description
    ));
}

#[test]
fn lists_the_names_and_descriptions_a_document_holds() {
    let held = parse(presented_article()).held_presentation();

    for id in NAMED.iter().chain(&[DETACHED, KEPT, UNRELATED]) {
        assert!(held.contains(&(id_of(id), ClearedField::Name)), "{id}");
    }
    for id in [DETACHED, KEPT, UNRELATED] {
        assert!(
            held.contains(&(id_of(id), ClearedField::Description)),
            "{id}"
        );
    }
    assert!(!held.contains(&(id_of(INTRO), ClearedField::Description)));
    assert_eq!(held.len(), NAMED.len() + 6);
}

#[test]
fn clears_only_the_values_that_differ_from_the_head() {
    let (head, stale) = head_and_variant(|document| {
        document["nodes"][INTRO]["name"] = json!("Earlier layer");
        document["nodes"][DETACHED]["alt"] = json!("Earlier relation");
    });
    let cleared: BTreeSet<(Id, ClearedField)> = [
        (id_of(INTRO), ClearedField::Name),
        (id_of(DETACHED), ClearedField::Description),
        (id_of(KEPT), ClearedField::Name),
        (id_of(KEPT), ClearedField::Description),
    ]
    .into();
    let head = parse(head);

    let cleaned = parse(stale).without_reintroduced_presentation(Some(&head), &cleared);

    let value = serde_json::to_value(&cleaned).unwrap();
    assert!(value["nodes"][INTRO].get("name").is_none());
    assert!(!value.to_string().contains("Earlier relation"));
    assert!(value["nodes"][DETACHED]["from"].get("anchor").is_none());
    assert_eq!(
        value["nodes"][DETACHED]["from"]["node"],
        json!(HISTORY_TEXT)
    );
    assert_eq!(
        value["nodes"][DETACHED]["name"],
        json!("Founding relation label")
    );
    assert_eq!(
        value["nodes"][KEPT],
        serde_json::to_value(&head).unwrap()["nodes"][KEPT]
    );
    assert!(!cleaned.reintroduces_presentation(Some(&head), &cleared));
}

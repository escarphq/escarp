// SPDX-License-Identifier: AGPL-3.0-only

use escarp_core::document::{NodeKind, PassageRole};
use serde_json::json;

use crate::fixtures::*;

#[test]
fn derives_the_title_from_the_root_heading() {
    let mut document = article();
    document["nodes"][TITLE]["content"] = json!([
        { "type": "text", "text": "  The " },
        { "type": "text", "text": "Escarp", "marks": [{ "type": "emphasis" }] },
        { "type": "citation", "id": id(100), "sources": [BOOK] },
        { "type": "badge", "label": "new" },
        { "type": "text", "text": " Project " }
    ]);

    assert_eq!(parse(document).title_text(), "The Escarp Project");
}

#[test]
fn reads_nodes_depth_first_without_shapes() {
    let document = parse(article());

    let order: Vec<String> = document
        .reading_order()
        .map(|(id, _)| id.to_string())
        .collect();

    assert_eq!(
        order,
        [
            ARTICLE,
            TITLE,
            INTRO,
            HISTORY,
            HISTORY_HEADING,
            HISTORY_TEXT,
            FIGURE,
            FACTS
        ]
    );
}

#[test]
fn includes_unknown_nodes_and_their_children_in_reading_order() {
    let mut document = article();
    document["nodes"][&id(100)] = json!({ "type": "carousel", "children": [FIGURE] });
    document["nodes"][ARTICLE]["children"] = json!([TITLE, id(100), INTRO, HISTORY, FACTS, SHAPE]);

    let order: Vec<String> = parse(document)
        .reading_order()
        .map(|(id, _)| id.to_string())
        .collect();

    assert_eq!(order[1..4], [TITLE.to_owned(), id(100), FIGURE.to_owned()]);
}

#[test]
fn lists_cited_sources_in_order_of_first_citation() {
    let mut document = article();
    document["nodes"][FIGURE]["caption"] = json!([
        { "type": "citation", "id": id(100), "sources": [BOOK] }
    ]);

    let cited: Vec<String> = parse(document)
        .cited_sources()
        .iter()
        .map(ToString::to_string)
        .collect();

    assert_eq!(cited, [PAPER, BOOK]);
}

#[test]
fn omits_uncited_sources() {
    let mut document = article();
    document["nodes"][INTRO] = paragraph_node(PARAGRAPH, json!([]));
    document["nodes"][HISTORY_TEXT]["blocks"][0]["content"][1]["sources"] = json!([BOOK]);

    let cited: Vec<String> = parse(document)
        .cited_sources()
        .iter()
        .map(ToString::to_string)
        .collect();

    assert_eq!(cited, [BOOK]);
}

#[test]
fn classifies_node_types() {
    let document = parse(article());
    let kind = |id: &str| &document.node(id.parse().unwrap()).unwrap().kind;

    assert!(kind(ARTICLE).is_container() && !kind(ARTICLE).is_placeable());
    assert!(kind(HISTORY).is_container() && !kind(HISTORY).is_placeable());
    for id in PLACEABLE_NODES {
        assert!(kind(id).is_placeable() && !kind(id).is_container(), "{id}");
    }
    assert!(kind(SHAPE).is_presentation());
    assert!(!kind(FIGURE).is_presentation());
    assert!(matches!(kind(TITLE), NodeKind::Heading { .. }));
}

fn passages(document: serde_json::Value) -> Vec<(PassageRole, String)> {
    parse(document)
        .text_passages()
        .into_iter()
        .map(|passage| (passage.role, passage.text))
        .collect()
}

#[test]
fn reads_text_passages_in_reading_order() {
    let expected = [
        (PassageRole::Title, "Escarp"),
        (PassageRole::Body, "Escarp is an open encyclopedia."),
        (PassageRole::Body, "Free"),
        (PassageRole::Heading, "History"),
        (PassageRole::Body, "Founded in 2026."),
        (PassageRole::AlternativeText, "The Escarp logo"),
        (PassageRole::Body, "Logo"),
        (PassageRole::Body, "License: AGPL-3.0-only"),
    ]
    .map(|(role, text)| (role, text.to_owned()));

    assert_eq!(passages(article()), expected);
}

#[test]
fn joins_marked_runs_within_a_word() {
    let mut document = article();
    document["nodes"][INTRO] = paragraph_node(
        PARAGRAPH,
        json!([
            { "type": "text", "text": "SiO" },
            { "type": "text", "text": "2", "marks": [{ "type": "subscript" }] },
            { "type": "badge", "label": "hidden" }
        ]),
    );

    assert_eq!(
        passages(document)[1],
        (PassageRole::Body, "SiO2".to_owned())
    );
}

#[test]
fn reads_passages_of_groups_and_unknown_containers() {
    let mut document = article();
    document["nodes"][&id(100)] = json!({ "type": "group", "children": [id(101)] });
    document["nodes"][&id(101)] = json!({ "type": "group", "children": [INTRO, SHAPE] });
    document["nodes"][&id(102)] =
        json!({ "type": "carousel", "label": "hidden", "children": [FACTS] });
    document["nodes"][ARTICLE]["children"] = json!([TITLE, id(100), id(102), HISTORY, FIGURE]);

    let texts: Vec<String> = passages(document)
        .into_iter()
        .map(|(_, text)| text)
        .collect();

    assert_eq!(
        texts[..4],
        [
            "Escarp",
            "Escarp is an open encyclopedia.",
            "Free",
            "License: AGPL-3.0-only"
        ]
    );
    assert!(!texts.iter().any(|text| text.contains("hidden")));
}

#[test]
fn omits_empty_passages_and_decorative_figures() {
    let mut document = article();
    document["nodes"][INTRO] = paragraph_node(PARAGRAPH, json!([]));
    document["nodes"][FIGURE] = json!({ "type": "figure", "media": MEDIA, "decorative": true });

    let roles: Vec<PassageRole> = passages(document)
        .into_iter()
        .map(|(role, _)| role)
        .collect();

    assert_eq!(
        roles,
        [
            PassageRole::Title,
            PassageRole::Heading,
            PassageRole::Body,
            PassageRole::Body
        ]
    );
}

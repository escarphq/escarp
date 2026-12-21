// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    Document, DocumentKind, Id, IdMapping, MappingError, ValidationLevel, remap_ids,
};
use serde_json::{Value, json};

use crate::fixtures::*;

const UNKNOWN_CONTAINER: &str = "00000000-0000-7000-8000-000000000500";
const UNKNOWN_CHILD: &str = "00000000-0000-7000-8000-000000000501";
const UNKNOWN_CHILD_PARAGRAPH: &str = "00000000-0000-7000-8000-000000000502";

pub fn id_of(value: &str) -> Id {
    value.parse().unwrap()
}

pub fn mapping_of(document: &Document) -> IdMapping {
    IdMapping::fresh_for(document.positional_ids())
}

pub fn fresh(mapping: &IdMapping, value: &str) -> String {
    mapping.get(id_of(value)).unwrap().to_string()
}

fn with_planted_ids(mut document: Value) -> Value {
    document["nodes"][INTRO]["blocks"][0]["content"] = json!([
        { "type": "text", "text": PARAGRAPH },
        { "type": "text", "text": format!("quote \"{TITLE}") },
        { "type": "citation", "id": CITATION, "sources": [PAPER], "locator": BOOK, "note": HISTORY }
    ]);
    document["nodes"][FIGURE]["alt"] = json!(FIGURE);
    document["nodes"][FIGURE]["media"] = json!(INTRO);
    document["nodes"][FIGURE]["extra"] = json!({ HISTORY: HISTORY_TEXT });
    document["sources"][PAPER]["csl"]["note"] = json!(PAPER);
    document["sources"][PAPER]["unknown"] = json!({ BOOK: [BOOK] });
    document["nodes"][SHAPE]["tag"] = json!(SHAPE);
    document
}

fn with_unknown_container(mut document: Value) -> Value {
    document["nodes"][UNKNOWN_CONTAINER] = json!({
        "type": "carousel",
        "children": [UNKNOWN_CHILD],
        "reference": UNKNOWN_CHILD
    });
    document["nodes"][UNKNOWN_CHILD] = json!({
        "type": "text",
        "blocks": [{
            "type": "paragraph",
            "id": UNKNOWN_CHILD_PARAGRAPH,
            "content": [{ "type": "text", "text": "Slide" }]
        }]
    });
    document["nodes"][ARTICLE]["children"] = json!([
        TITLE,
        INTRO,
        HISTORY,
        FIGURE,
        FACTS,
        SHAPE,
        UNKNOWN_CONTAINER
    ]);
    document
}

#[test]
fn remap_changes_exactly_the_identifier_positions() {
    let original = with_planted_ids(article());
    let document = parse(original.clone());
    let mapping = mapping_of(&document);

    let remapped = remap_ids(&original, &mapping);
    let remapped_document = parse(remapped.clone());

    let expected: BTreeSet<Id> = document
        .positional_ids()
        .into_iter()
        .map(|id| mapping.get(id).unwrap())
        .collect();
    assert_eq!(remapped_document.positional_ids(), expected);
    assert_eq!(remapped["root"], fresh(&mapping, ARTICLE));
    let intro = &remapped["nodes"][fresh(&mapping, INTRO)];
    assert_eq!(intro["blocks"][0]["id"], fresh(&mapping, PARAGRAPH));
    assert_eq!(intro["blocks"][1]["id"], fresh(&mapping, LIST));
    assert_eq!(
        intro["blocks"][1]["items"][0]["id"],
        fresh(&mapping, LIST_ITEM)
    );
    let citation = &intro["blocks"][0]["content"][2];
    assert_eq!(citation["id"], fresh(&mapping, CITATION));
    assert_eq!(citation["sources"], json!([fresh(&mapping, PAPER)]));
    let entry = &remapped["nodes"][fresh(&mapping, FACTS)]["entries"][0];
    assert_eq!(entry["id"], fresh(&mapping, FACT_ENTRY));
    assert!(remapped["sources"][fresh(&mapping, BOOK)].is_object());
}

#[test]
fn remap_rewrites_children_lists_in_tree_order() {
    let original = article();
    let mapping = mapping_of(&parse(original.clone()));

    let remapped = remap_ids(&original, &mapping);

    assert_eq!(
        remapped["nodes"][remapped["root"].as_str().unwrap()]["children"],
        json!([
            fresh(&mapping, TITLE),
            fresh(&mapping, INTRO),
            fresh(&mapping, HISTORY),
            fresh(&mapping, FIGURE),
            fresh(&mapping, FACTS),
            fresh(&mapping, SHAPE)
        ])
    );
}

#[test]
fn remap_never_touches_planted_strings_or_unknown_fields() {
    let original = with_planted_ids(article());
    let mapping = mapping_of(&parse(original.clone()));

    let remapped = remap_ids(&original, &mapping);

    let intro = &remapped["nodes"][fresh(&mapping, INTRO)]["blocks"][0]["content"];
    assert_eq!(intro[0]["text"], PARAGRAPH);
    assert_eq!(intro[1]["text"], format!("quote \"{TITLE}"));
    assert_eq!(intro[2]["locator"], BOOK);
    assert_eq!(intro[2]["note"], HISTORY);
    let figure = &remapped["nodes"][fresh(&mapping, FIGURE)];
    assert_eq!(figure["alt"], FIGURE);
    assert_eq!(figure["extra"], json!({ HISTORY: HISTORY_TEXT }));
    let paper = &remapped["sources"][fresh(&mapping, PAPER)];
    assert_eq!(paper["csl"]["note"], PAPER);
    assert_eq!(paper["unknown"], json!({ BOOK: [BOOK] }));
    assert_eq!(remapped["nodes"][fresh(&mapping, SHAPE)]["tag"], SHAPE);
}

#[test]
fn remap_keeps_media_references_even_when_they_equal_a_mapped_id() {
    let mut original = article();
    original["nodes"][FIGURE]["media"] = json!(INTRO);
    let mapping = mapping_of(&parse(original.clone()));

    let remapped = remap_ids(&original, &mapping);

    assert_eq!(remapped["nodes"][fresh(&mapping, FIGURE)]["media"], INTRO);
}

#[test]
fn remap_rewrites_the_children_of_unknown_containers_only() {
    let original = with_unknown_container(article());
    let document = parse(original.clone());
    let mapping = mapping_of(&document);

    let remapped = remap_ids(&original, &mapping);

    let container = &remapped["nodes"][fresh(&mapping, UNKNOWN_CONTAINER)];
    assert_eq!(
        container["children"],
        json!([fresh(&mapping, UNKNOWN_CHILD)])
    );
    assert_eq!(container["reference"], UNKNOWN_CHILD);
    assert_eq!(
        parse(remapped).positional_ids().len(),
        document.positional_ids().len()
    );
}

#[test]
fn remap_leaves_frames_and_layouts_byte_identical() {
    let original = article_with_wide_layout();
    let mapping = mapping_of(&parse(original.clone()));

    let remapped = remap_ids(&original, &mapping);

    assert_eq!(
        remapped["nodes"][fresh(&mapping, ARTICLE)]["layouts"],
        original["nodes"][ARTICLE]["layouts"]
    );
    for node in PLACEABLE_NODES {
        assert_eq!(
            remapped["nodes"][fresh(&mapping, node)]["frames"],
            original["nodes"][node]["frames"]
        );
    }
}

#[test]
fn remap_without_matching_ids_changes_nothing() {
    let original = with_unknown_container(with_planted_ids(article_with_wide_layout()));

    assert_eq!(remap_ids(&original, &IdMapping::default()), original);
    assert_eq!(
        remap_ids(
            &original,
            &IdMapping::from_pairs([(id_of(&id(900)), id_of(&id(901)))]).unwrap()
        ),
        original
    );
}

#[test]
fn remap_does_not_canonicalize() {
    let mut original = article();
    original["nodes"][TITLE]["content"][0]["marks"] = json!([]);
    original["nodes"][SHAPE]["frames"] = json!({});
    let mapping = mapping_of(&parse(original.clone()));

    let remapped = remap_ids(&original, &mapping);

    assert_eq!(
        remapped["nodes"][fresh(&mapping, TITLE)]["content"][0]["marks"],
        json!([])
    );
    assert_eq!(
        remapped["nodes"][fresh(&mapping, SHAPE)]["frames"],
        json!({})
    );
}

#[test]
fn remap_then_parse_equals_the_remap_of_the_parsed_document() {
    let mut original = with_unknown_container(with_planted_ids(article_with_wide_layout()));
    original["nodes"][UNKNOWN_CHILD]["frames"] =
        json!({ "wide": { "x": 0, "y": 900, "width": 300, "height": 40, "z": 1 } });
    let document = parse(original.clone());
    let mapping = mapping_of(&document);

    let remapped = parse(remap_ids(&original, &mapping));

    assert_eq!(remapped.title_text(), document.title_text());
    assert_eq!(remapped.text_passages(), document.text_passages());
    assert_eq!(
        remapped.canvas_heights().len(),
        document.canvas_heights().len()
    );
    assert_eq!(
        remapped.cited_sources(),
        document
            .cited_sources()
            .into_iter()
            .map(|source| mapping.get(source).unwrap())
            .collect::<Vec<_>>()
    );
}

#[test]
fn remap_works_on_drafts_and_profiles() {
    let mut draft = article();
    draft["nodes"][TITLE]["content"] = json!([{ "type": "text", "text": " " }]);
    draft["nodes"][FIGURE]["alt"] = json!("");
    draft["nodes"][INTRO]["blocks"][0]["content"] =
        json!([{ "type": "citation", "id": CITATION, "sources": [id(700)] }]);
    let mut profile = article();
    profile["nodes"][ARTICLE]["type"] = json!("profile");
    for (value, kind, level) in [
        (draft, DocumentKind::Article, ValidationLevel::Draft),
        (profile, DocumentKind::Profile, ValidationLevel::Publication),
    ] {
        let original = Document::from_value_with(value.clone(), kind, level)
            .unwrap()
            .document;
        let mapping = mapping_of(&original);

        let remapped = remap_ids(&value, &mapping);

        let reparsed = Document::from_value_with(remapped, kind, level)
            .unwrap()
            .document;
        assert_eq!(reparsed.root(), mapping.get(original.root()).unwrap());
    }
}

#[test]
fn positional_ids_ignore_text_and_media() {
    let document = parse(with_planted_ids(article()));
    let ids = document.positional_ids();

    assert!(ids.contains(&id_of(PARAGRAPH)));
    assert!(ids.contains(&id_of(CITATION)));
    assert!(ids.contains(&id_of(BOOK)));
    assert!(ids.contains(&id_of(FACT_ENTRY)));
    assert!(!ids.contains(&id_of(MEDIA)));
    assert_eq!(ids.len(), 18);
}

#[test]
fn fresh_mappings_use_new_unique_version_7_identifiers() {
    let retired: Vec<Id> = (1..=50).map(|number| id_of(&id(number))).collect();

    let mapping = IdMapping::fresh_for(retired.clone());

    assert_eq!(mapping.len(), 50);
    let fresh_ids: BTreeSet<Id> = mapping.pairs().map(|(_, fresh)| fresh).collect();
    assert_eq!(fresh_ids.len(), 50);
    assert!(fresh_ids.iter().all(|fresh| !retired.contains(fresh)));
    assert!(
        fresh_ids
            .iter()
            .all(|fresh| fresh.as_uuid().get_version_num() == 7)
    );
}

#[test]
fn explicit_mappings_must_be_injective_and_not_chained() {
    let (a, b, c) = (id_of(&id(1)), id_of(&id(2)), id_of(&id(3)));

    assert_eq!(
        IdMapping::from_pairs([(a, b), (a, c)]).unwrap_err(),
        MappingError::DuplicateRetired(a)
    );
    assert_eq!(
        IdMapping::from_pairs([(a, c), (b, c)]).unwrap_err(),
        MappingError::DuplicateFresh(c)
    );
    assert_eq!(
        IdMapping::from_pairs([(a, b), (b, c)]).unwrap_err(),
        MappingError::FreshIsRetired(b)
    );
    assert_eq!(IdMapping::from_pairs([(a, b)]).unwrap().get(a), Some(b));
}

#[test]
fn extended_mappings_keep_their_pairs_and_add_only_missing_ones() {
    let known = id_of(UNKNOWN_CONTAINER);
    let replacement = id_of(UNKNOWN_CHILD);
    let missing = id_of(UNKNOWN_CHILD_PARAGRAPH);
    let mapping = IdMapping::from_pairs([(known, replacement)]).unwrap();

    let extended = mapping.extended_for([known, replacement, missing]);

    assert_eq!(extended.get(known), Some(replacement));
    assert_eq!(extended.get(replacement), None);
    let fresh = extended.get(missing).unwrap();
    assert!(![known, replacement, missing].contains(&fresh));
    assert_eq!(extended.pairs().count(), 2);
    assert!(IdMapping::from_pairs(extended.pairs()).is_ok());
}

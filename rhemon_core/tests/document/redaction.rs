// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    Document, DocumentKind, Id, IdMapping, RedactError, RedactionPlan, RedactionTargets,
    RetirementIndex, ValidationLevel, redact, redact_draft, redaction_fallback_document,
};
use serde_json::{Value, json};

use crate::{
    fixtures::*,
    remap::{id_of, mapping_of},
};

const SUB_SECTION: &str = "00000000-0000-7000-8000-000000000600";
const SUB_HEADING: &str = "00000000-0000-7000-8000-000000000601";
const SUB_TEXT: &str = "00000000-0000-7000-8000-000000000602";
const SUB_PARAGRAPH: &str = "00000000-0000-7000-8000-000000000603";
const FREE_GROUP: &str = "00000000-0000-7000-8000-000000000610";
const FREE_GROUP_TEXT: &str = "00000000-0000-7000-8000-000000000611";
const FREE_GROUP_PARAGRAPH: &str = "00000000-0000-7000-8000-000000000612";
const AUTO_GROUP: &str = "00000000-0000-7000-8000-000000000620";
const AUTO_GROUP_TEXT: &str = "00000000-0000-7000-8000-000000000621";
const AUTO_GROUP_PARAGRAPH: &str = "00000000-0000-7000-8000-000000000622";
const OTHER_SOURCE: &str = "00000000-0000-7000-8000-000000000631";
const OTHER_CITATION: &str = "00000000-0000-7000-8000-000000000632";
const SECRET_SUB: &str = "secret in the nested section";
const SECRET_FREE: &str = "secret in the free group";
const SECRET_AUTO: &str = "secret in the auto group";

fn frame(y: i32) -> Value {
    json!({ "x": 10, "y": y, "width": 300, "height": 40, "rotation": 5, "z": 4 })
}

fn text_node(paragraph: &str, text: &str) -> Value {
    paragraph_node(paragraph, json!([{ "type": "text", "text": text }]))
}

fn with_nested_content(mut document: Value, framed: bool) -> Value {
    let framed_node = |mut node: Value, y: i32| {
        if framed {
            node["frames"] = json!({ "wide": frame(y) });
        }
        node
    };
    document["nodes"][SUB_SECTION] =
        json!({ "type": "section", "children": [SUB_HEADING, SUB_TEXT] });
    document["nodes"][SUB_HEADING] = framed_node(heading("Sub"), 2000);
    document["nodes"][SUB_TEXT] = framed_node(text_node(SUB_PARAGRAPH, SECRET_SUB), 2100);
    document["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, HISTORY_TEXT, SUB_SECTION]);
    document
}

fn with_groups(mut document: Value) -> Value {
    document["nodes"][FREE_GROUP] = json!({
        "type": "group",
        "children": [FREE_GROUP_TEXT],
        "layouts": { "wide": { "mode": "free", "width": 600, "height": 300 } },
        "frames": { "wide": frame(2200) }
    });
    document["nodes"][FREE_GROUP_TEXT] = text_node(FREE_GROUP_PARAGRAPH, SECRET_FREE);
    document["nodes"][FREE_GROUP_TEXT]["frames"] = json!({ "wide": frame(20) });
    document["nodes"][AUTO_GROUP] = json!({
        "type": "group",
        "children": [AUTO_GROUP_TEXT],
        "layouts": { "wide": { "mode": "auto", "direction": "column", "gap": 8, "padding": 0, "align": "start" } },
        "frames": { "wide": frame(2300) }
    });
    document["nodes"][AUTO_GROUP_TEXT] = text_node(AUTO_GROUP_PARAGRAPH, SECRET_AUTO);
    document["nodes"][ARTICLE]["children"] = json!([
        TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE, FREE_GROUP, AUTO_GROUP
    ]);
    document
}

fn free_article() -> Value {
    with_groups(with_nested_content(article_with_wide_layout(), true))
}

fn targets(ids: &[&str]) -> RedactionTargets {
    RedactionTargets::Elements(ids.iter().map(|id| id_of(id)).collect())
}

pub struct Outcome {
    pub value: Value,
    pub document: Document,
    pub mapping: IdMapping,
    pub plan: RedactionPlan,
}

impl Outcome {
    pub fn fresh(&self, original: &str) -> String {
        self.mapping
            .get(id_of(original))
            .map_or_else(|| original.to_owned(), |fresh| fresh.to_string())
    }

    pub fn node(&self, retired: &str) -> &Value {
        &self.value["nodes"][self.fresh(retired)]
    }
}

pub fn redaction_of(source: Value, targets: &RedactionTargets) -> Result<Outcome, RedactError> {
    let document = parse(source);
    let plan = RedactionPlan::new(&document, targets).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());
    let result = redact(&document, targets, &mapping)?;
    Ok(Outcome {
        value: serde_json::to_value(&result).unwrap(),
        document: result,
        mapping,
        plan,
    })
}

pub fn redacted(source: Value, ids: &[&str]) -> Outcome {
    redaction_of(source, &targets(ids)).unwrap()
}

fn marker_node(frames: Value) -> Value {
    json!({ "type": "redacted", "frames": frames })
}

pub fn ids(values: &[&str]) -> BTreeSet<Id> {
    values.iter().map(|value| id_of(value)).collect()
}

pub fn assert_secret_gone(outcome: &Outcome, secret: &str) {
    assert!(!outcome.value.to_string().contains(secret));
}

#[test]
fn placeable_nodes_become_redacted_nodes_with_their_frames() {
    let source = article_with_wide_layout();
    for node in [INTRO, FIGURE, FACTS, SHAPE, HISTORY_TEXT] {
        let outcome = redacted(source.clone(), &[node]);

        assert_eq!(
            outcome.node(node),
            &marker_node(source["nodes"][node]["frames"].clone()),
            "{node}"
        );
    }
}

#[test]
fn redacted_nodes_drop_frame_extras_and_keep_rotation() {
    let mut source = article_with_wide_layout();
    source["nodes"][SHAPE]["frames"]["wide"]["rotation"] = json!(15);
    source["nodes"][SHAPE]["frames"]["wide"]["pin"] = json!("kept?");

    let outcome = redacted(source.clone(), &[SHAPE]);

    let frame = &outcome.node(SHAPE)["frames"]["wide"];
    assert_eq!(frame["rotation"], 15);
    assert!(frame.get("pin").is_none());
}

#[test]
fn paths_become_redacted_nodes() {
    let mut source = article_with_wide_layout();
    source["nodes"][id(700)] = json!({
        "type": "path",
        "width": 100,
        "height": 50,
        "points": [{ "x": 0, "y": 0 }, { "x": 100, "y": 50 }],
        "closed": true,
        "fill": "#336699",
        "alt": "secret path",
        "frames": { "wide": frame(2400) }
    });
    source["nodes"][ARTICLE]["children"] =
        json!([TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE, id(700)]);

    let outcome = redacted(source, &[&id(700)]);

    assert_eq!(
        outcome.node(&id(700)),
        &marker_node(json!({ "wide": frame(2400) }))
    );
    assert_secret_gone(&outcome, "secret path");
}

#[test]
fn sections_become_redacted_nodes_with_the_frame_of_their_heading() {
    let source = free_article();

    let outcome = redacted(source.clone(), &[HISTORY]);

    assert_eq!(
        outcome.node(HISTORY),
        &marker_node(source["nodes"][HISTORY_HEADING]["frames"].clone())
    );
    assert_secret_gone(&outcome, SECRET_SUB);
    assert!(outcome.value["nodes"].get(HISTORY_HEADING).is_none());
}

#[test]
fn sections_take_a_frame_for_every_own_free_breakpoint() {
    let mut source = article();
    source["nodes"][ARTICLE]["layouts"] = json!({
        "compact": { "mode": "free", "width": 400, "height": 2000 },
        "wide": { "mode": "free", "width": 1200, "height": 2400 }
    });
    for (index, node) in PLACEABLE_NODES.iter().enumerate() {
        source["nodes"][node]["frames"] = json!({
            "compact": { "x": 0, "y": 100 * index, "width": 300, "height": 80, "z": index },
            "wide": { "x": 40, "y": 100 * index, "width": 600, "height": 80, "z": index }
        });
    }

    let outcome = redacted(source.clone(), &[HISTORY]);

    assert_eq!(
        outcome.node(HISTORY),
        &marker_node(source["nodes"][HISTORY_HEADING]["frames"].clone())
    );
}

#[test]
fn nested_sections_use_their_own_heading_frame() {
    let source = free_article();

    let outcome = redacted(source.clone(), &[SUB_SECTION]);

    assert_eq!(
        outcome.node(SUB_SECTION),
        &marker_node(source["nodes"][SUB_HEADING]["frames"].clone())
    );
    assert!(outcome.node(HISTORY_TEXT).is_object());
    assert_secret_gone(&outcome, SECRET_SUB);
}

#[test]
fn sections_in_flow_layouts_become_frameless_redacted_nodes() {
    let source = with_nested_content(article(), false);

    let outcome = redacted(source, &[HISTORY]);

    assert_eq!(outcome.node(HISTORY), &json!({ "type": "redacted" }));
}

#[test]
fn nodes_in_auto_groups_become_redacted_nodes_without_frames() {
    let source = free_article();

    let outcome = redacted(source, &[AUTO_GROUP_TEXT]);

    assert_eq!(
        outcome.node(AUTO_GROUP_TEXT),
        &json!({ "type": "redacted" })
    );
    assert_eq!(
        outcome.node(AUTO_GROUP)["children"],
        json!([outcome.fresh(AUTO_GROUP_TEXT)])
    );
}

#[test]
fn nodes_in_free_groups_keep_frames_relative_to_their_group() {
    let source = free_article();

    let outcome = redacted(source, &[FREE_GROUP_TEXT]);

    assert_eq!(
        outcome.node(FREE_GROUP_TEXT),
        &marker_node(json!({ "wide": frame(20) }))
    );
}

#[test]
fn groups_become_redacted_nodes_and_their_subtrees_are_retired() {
    let source = free_article();

    let outcome = redacted(source, &[FREE_GROUP, AUTO_GROUP]);

    assert_eq!(
        outcome.node(FREE_GROUP),
        &marker_node(json!({ "wide": frame(2200) }))
    );
    assert_eq!(
        outcome.node(AUTO_GROUP),
        &marker_node(json!({ "wide": frame(2300) }))
    );
    assert_secret_gone(&outcome, SECRET_FREE);
    assert_secret_gone(&outcome, SECRET_AUTO);
    assert!(outcome.plan.retired.is_superset(&ids(&[
        FREE_GROUP,
        FREE_GROUP_TEXT,
        FREE_GROUP_PARAGRAPH,
        AUTO_GROUP,
        AUTO_GROUP_TEXT,
        AUTO_GROUP_PARAGRAPH
    ])));
}

#[test]
fn the_retired_set_covers_every_element_below_a_targeted_container() {
    let outcome = redacted(article(), &[HISTORY]);

    assert_eq!(
        outcome.plan.retired,
        ids(&[
            HISTORY,
            HISTORY_HEADING,
            HISTORY_TEXT,
            HISTORY_PARAGRAPH,
            HISTORY_CITATION,
            BOOK
        ])
    );
    for retired in &outcome.plan.retired {
        assert!(!outcome.document.positional_ids().contains(retired));
    }
}

#[test]
fn every_retired_identifier_gets_its_fresh_replacement() {
    let outcome = redacted(article(), &[HISTORY]);

    for (retired, fresh) in outcome.mapping.pairs() {
        assert_ne!(retired, fresh);
    }
    assert_eq!(outcome.mapping.len(), outcome.plan.retired.len());
}

#[test]
fn headings_keep_only_their_marker() {
    let mut source = article();
    source["nodes"][HISTORY_HEADING]["note"] = json!("unknown");

    let outcome = redacted(source, &[HISTORY_HEADING, TITLE]);

    for heading in [HISTORY_HEADING, TITLE] {
        assert_eq!(
            outcome.node(heading),
            &json!({ "type": "heading", "content": [{ "type": "redaction" }] })
        );
    }
    assert_eq!(outcome.document.title_text(), "");
}

#[test]
fn the_root_heading_may_be_redacted_without_touching_the_rest() {
    let outcome = redacted(article_with_wide_layout(), &[TITLE]);

    assert_eq!(
        outcome.node(TITLE)["frames"],
        article_with_wide_layout()["nodes"][TITLE]["frames"]
    );
    assert_eq!(outcome.node(INTRO)["type"], "text");
}

#[test]
fn paragraphs_list_items_and_fact_entries_keep_only_their_marker() {
    let mut source = article();
    source["nodes"][INTRO]["blocks"][0]["note"] = json!("unknown");
    source["nodes"][INTRO]["blocks"][1]["items"][0]["note"] = json!("unknown");
    source["nodes"][FACTS]["entries"][0]["note"] = json!("unknown");

    let outcome = redacted(source, &[PARAGRAPH, LIST_ITEM, FACT_ENTRY]);

    let blocks = &outcome.node(INTRO)["blocks"];
    assert_eq!(
        blocks[0],
        json!({ "type": "paragraph", "id": outcome.fresh(PARAGRAPH), "content": [{ "type": "redaction" }] })
    );
    assert_eq!(
        blocks[1]["items"][0],
        json!({ "id": outcome.fresh(LIST_ITEM), "content": [{ "type": "redaction" }] })
    );
    assert_eq!(blocks[1]["id"], LIST);
    assert_eq!(
        outcome.node(FACTS)["entries"][0],
        json!({
            "id": outcome.fresh(FACT_ENTRY),
            "label": [{ "type": "redaction" }],
            "value": [{ "type": "redaction" }]
        })
    );
}

#[test]
fn lists_become_a_single_marked_paragraph() {
    let outcome = redacted(article(), &[LIST]);

    assert_eq!(
        outcome.node(INTRO)["blocks"][1],
        json!({ "type": "paragraph", "id": outcome.fresh(LIST), "content": [{ "type": "redaction" }] })
    );
    assert!(outcome.plan.retired.contains(&id_of(LIST_ITEM)));
}

#[test]
fn citations_are_replaced_in_place() {
    let outcome = redacted(article(), &[CITATION]);

    let content = &outcome.node(INTRO)["blocks"][0]["content"];
    assert_eq!(content[3], json!({ "type": "redaction" }));
    assert_eq!(content.as_array().unwrap().len(), 4);
    assert_eq!(content[0]["text"], "Rhemon is an ");
}

#[test]
fn sources_become_redacted_sources_and_citations_follow_the_new_id() {
    let mut source = article();
    source["nodes"][INTRO]["blocks"][0]["content"][3]["locator"] = json!("p. 3");

    let outcome = redacted(source, &[PAPER]);

    let fresh = outcome.fresh(PAPER);
    assert_eq!(
        outcome.value["sources"][&fresh],
        json!({ "redacted": true })
    );
    assert!(outcome.value["sources"].get(PAPER).is_none());
    let citation = &outcome.node(INTRO)["blocks"][0]["content"][3];
    assert_eq!(citation["sources"], json!([fresh]));
    assert!(citation.get("locator").is_none());
    assert!(outcome.document.cited_sources().contains(&id_of(&fresh)));
}

#[test]
fn locators_stay_while_a_citation_still_has_a_visible_source() {
    let partial = redacted(article(), &[BOOK]);
    let complete = redacted(article(), &[BOOK, PAPER]);

    let kept = &partial.node(HISTORY_TEXT)["blocks"][0]["content"][1];
    let dropped = &complete.node(HISTORY_TEXT)["blocks"][0]["content"][1];
    assert_eq!(kept["locator"], "p. 12");
    assert!(dropped.get("locator").is_none());
}

#[test]
fn a_source_left_uncited_by_the_redaction_is_redacted_too() {
    let outcome = redacted(article(), &[HISTORY_CITATION]);

    assert_eq!(outcome.plan.implied_sources, ids(&[BOOK]));
    assert_eq!(
        outcome.value["sources"][outcome.fresh(BOOK)],
        json!({ "redacted": true })
    );
    assert_eq!(
        outcome.value["sources"][PAPER]["csl"]["type"],
        "article-journal"
    );
}

#[test]
fn sources_that_are_still_cited_are_not_implied() {
    let outcome = redacted(article(), &[CITATION]);

    assert!(outcome.plan.implied_sources.is_empty());
    assert!(outcome.value["sources"][PAPER]["csl"].is_object());
}

#[test]
fn sources_cited_elsewhere_after_the_redaction_stay_visible() {
    let mut source = article();
    source["sources"][OTHER_SOURCE] = json!({ "csl": { "type": "book", "title": "Other" } });
    source["nodes"][HISTORY_TEXT]["blocks"][0]["content"] = json!([
        { "type": "citation", "id": HISTORY_CITATION, "sources": [BOOK] },
        { "type": "citation", "id": OTHER_CITATION, "sources": [BOOK] }
    ]);

    let outcome = redacted(source, &[HISTORY_CITATION]);

    assert!(outcome.plan.implied_sources.is_empty());
}

#[test]
fn whole_revisions_redact_everything_below_the_root() {
    let source = article_with_wide_layout();
    let document = parse(source.clone());

    let outcome = redaction_of(source.clone(), &RedactionTargets::Everything).unwrap();

    let expected_retired: BTreeSet<Id> = document
        .positional_ids()
        .into_iter()
        .filter(|id| *id != document.root())
        .collect();
    assert_eq!(outcome.plan.retired, expected_retired);
    assert_eq!(outcome.value["root"], ARTICLE);
    assert_eq!(
        outcome.node(TITLE)["content"],
        json!([{ "type": "redaction" }])
    );
    for node in [INTRO, HISTORY, FIGURE, FACTS, SHAPE] {
        assert_eq!(outcome.node(node)["type"], "redacted", "{node}");
    }
    assert_eq!(
        outcome.node(HISTORY)["frames"],
        source["nodes"][HISTORY_HEADING]["frames"]
    );
    assert!(
        outcome.value["sources"]
            .as_object()
            .unwrap()
            .values()
            .all(|source| source == &json!({ "redacted": true }))
    );
    assert_eq!(outcome.value["nodes"].as_object().unwrap().len(), 7);
    assert_eq!(
        outcome.value["nodes"][ARTICLE]["layouts"],
        source["nodes"][ARTICLE]["layouts"]
    );
    assert!(outcome.plan.contains_target);
    assert_eq!(outcome.plan.media, ids(&[MEDIA]));
}

#[test]
fn whole_revisions_work_for_documents_without_content_below_the_title() {
    let mut source = article();
    source["nodes"][ARTICLE]["children"] = json!([TITLE]);
    source["nodes"]
        .as_object_mut()
        .unwrap()
        .retain(|key, _| key == ARTICLE || key == TITLE);
    source["sources"] = json!({});

    let outcome = redaction_of(source, &RedactionTargets::Everything).unwrap();

    assert_eq!(outcome.document.title_text(), "");
}

#[test]
fn the_root_cannot_be_a_target() {
    let document = parse(article());
    let targets = targets(&[ARTICLE]);

    assert_eq!(
        RedactionPlan::new(&document, &targets).unwrap_err(),
        RedactError::RootTargeted
    );
    assert_eq!(
        redact(&document, &targets, &IdMapping::default()).unwrap_err(),
        RedactError::RootTargeted
    );
}

#[test]
fn plans_list_the_media_inside_redacted_subtrees() {
    let mut source = free_article();
    source["nodes"][FREE_GROUP_TEXT] = json!({
        "type": "figure",
        "media": id(800),
        "alt": "Inside",
        "frames": { "wide": frame(20) }
    });
    let document = parse(source);

    let plan = RedactionPlan::new(&document, &targets(&[FREE_GROUP, FIGURE])).unwrap();

    assert_eq!(plan.media, ids(&[MEDIA, &id(800)]));
}

#[test]
fn plans_report_whether_the_document_holds_a_target() {
    let document = parse(article());

    let missing = RedactionPlan::new(&document, &targets(&[&id(900)])).unwrap();
    let present = RedactionPlan::new(&document, &targets(&[PARAGRAPH])).unwrap();

    assert!(!missing.contains_target);
    assert!(missing.retired.is_empty());
    assert!(present.contains_target);
}

#[test]
fn identifiers_in_text_are_not_targets() {
    let mut source = article();
    source["nodes"][INTRO]["blocks"][0]["content"][0]["text"] = json!(HISTORY_PARAGRAPH);
    let document = parse(source);

    let plan = RedactionPlan::new(&document, &targets(&[&id(900)])).unwrap();

    assert!(!plan.contains_target);
}

#[test]
fn redacting_without_a_target_changes_nothing() {
    let source = article_with_wide_layout();
    let document = parse(source.clone());

    let result = redact(&document, &targets(&[&id(900)]), &IdMapping::default()).unwrap();

    assert_eq!(result, document);
}

#[test]
fn redacting_again_changes_nothing() {
    let source = free_article();
    let target = targets(&[HISTORY, PARAGRAPH, BOOK, FIGURE]);
    let first = redaction_of(source, &target).unwrap();

    let plan = RedactionPlan::new(&first.document, &target).unwrap();
    let second = redact(&first.document, &target, &IdMapping::default()).unwrap();

    assert!(!plan.contains_target);
    assert_eq!(second, first.document);
}

#[test]
fn a_missing_replacement_is_reported() {
    let document = parse(article());

    let error = redact(&document, &targets(&[PARAGRAPH]), &IdMapping::default()).unwrap_err();

    assert_eq!(error, RedactError::MissingReplacement(id_of(PARAGRAPH)));
}

#[test]
fn a_mapping_for_a_larger_set_remaps_ids_outside_the_targets() {
    let document = parse(article());
    let mapping = mapping_of(&document);

    let result = redact(&document, &targets(&[PARAGRAPH]), &mapping).unwrap();

    assert!(
        result
            .positional_ids()
            .is_disjoint(&document.positional_ids())
    );
}

#[test]
fn results_are_valid_publication_documents_that_parse_again() {
    for source in [article(), free_article()] {
        let outcome = redacted(source, &[HISTORY, PARAGRAPH, FACT_ENTRY, BOOK]);

        assert_eq!(parse(outcome.value.clone()), outcome.document);
    }
}

#[test]
fn marker_owners_of_a_redaction_are_its_fresh_elements() {
    let outcome = redacted(article(), &[HISTORY, PARAGRAPH, BOOK]);

    assert_eq!(
        outcome.document.marker_owners(),
        BTreeSet::from([
            id_of(&outcome.fresh(HISTORY)),
            id_of(&outcome.fresh(PARAGRAPH)),
            id_of(&outcome.fresh(BOOK)),
            id_of(&outcome.fresh(PAPER)),
        ])
    );
}

#[test]
fn profile_documents_are_redacted_like_articles() {
    let mut source = article_with_wide_layout();
    source["nodes"][ARTICLE]["type"] = json!("profile");
    let document =
        Document::from_value_with(source, DocumentKind::Profile, ValidationLevel::Publication)
            .unwrap()
            .document;
    let target = targets(&[HISTORY, PARAGRAPH]);
    let plan = RedactionPlan::new(&document, &target).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());

    let result = redact(&document, &target, &mapping).unwrap();

    assert_eq!(result.kind(), DocumentKind::Profile);
    assert_eq!(
        result.node(result.root()).unwrap().kind.type_name(),
        "profile"
    );
    assert!(plan.contains_target);
}

#[test]
fn the_draft_variant_keeps_incomplete_documents_valid() {
    let mut source = article();
    source["nodes"][FIGURE]["alt"] = json!("");
    source["nodes"][HISTORY_HEADING]["content"] = json!([{ "type": "text", "text": " " }]);
    let draft = Document::from_value_with(source, DocumentKind::Article, ValidationLevel::Draft)
        .unwrap()
        .document;
    let target = targets(&[PARAGRAPH]);
    let plan = RedactionPlan::new(&draft, &target).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());

    let result = redact_draft(&draft, &target, &mapping).unwrap();

    assert!(result.positional_ids().is_disjoint(&plan.retired));
    assert!(matches!(
        redact(&draft, &target, &mapping).unwrap_err(),
        RedactError::Invalid(_)
    ));
}

#[test]
fn the_draft_variant_does_not_add_implied_sources() {
    let document = parse(article());
    let target = targets(&[HISTORY_CITATION]);
    let mapping = IdMapping::fresh_for([id_of(HISTORY_CITATION)]);

    let result = redact_draft(&document, &target, &mapping).unwrap();

    assert!(
        result
            .sources()
            .values()
            .all(|source| !source.is_redacted())
    );
}

#[test]
fn unknown_nodes_below_targets_are_removed_with_them() {
    let mut source = article_with_wide_layout();
    source["nodes"][id(950)] = json!({
        "type": "carousel",
        "children": [id(951)],
        "frames": { "wide": frame(2400) },
        "note": "secret note"
    });
    source["nodes"][id(951)] = text_node(id(952).as_str(), "secret slide");
    source["nodes"][id(951)]["frames"] = json!({ "wide": frame(2500) });
    source["nodes"][ARTICLE]["children"] =
        json!([TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE, id(950)]);

    let outcome = redacted(source, &[&id(950)]);

    assert_eq!(
        outcome.node(&id(950)),
        &marker_node(json!({ "wide": frame(2400) }))
    );
    assert_secret_gone(&outcome, "secret note");
    assert_secret_gone(&outcome, "secret slide");
    assert!(outcome.plan.retired.contains(&id_of(&id(952))));
}

#[test]
fn the_fallback_document_is_valid_and_fully_marked() {
    for kind in [DocumentKind::Article, DocumentKind::Profile] {
        let document = redaction_fallback_document(kind).unwrap();

        assert_eq!(document.kind(), kind);
        assert_eq!(document.nodes().len(), 3);
        assert!(document.sources().is_empty());
        assert_eq!(document.marker_owners().len(), 2);
        assert_eq!(document.title_text(), "");
        let value = serde_json::to_value(&document).unwrap();
        assert_eq!(
            Document::from_value_with(value, kind, ValidationLevel::Publication)
                .unwrap()
                .document,
            document
        );
    }
}

#[test]
fn fallback_documents_use_fresh_identifiers() {
    let first = redaction_fallback_document(DocumentKind::Article).unwrap();
    let second = redaction_fallback_document(DocumentKind::Article).unwrap();

    assert!(first.positional_ids().is_disjoint(&second.positional_ids()));
}

#[test]
fn marked_headings_lose_unknown_frame_fields() {
    let mut source = article_with_wide_layout();
    source["nodes"][HISTORY_HEADING]["frames"]["wide"]["pin"] = json!("kept?");

    let outcome = redacted(source, &[HISTORY_HEADING]);

    let heading = outcome.node(HISTORY_HEADING);
    assert_eq!(heading["content"], json!([{ "type": "redaction" }]));
    assert!(heading["frames"]["wide"].get("pin").is_none());
    assert_eq!(heading["frames"]["wide"]["width"], 600);
}

#[test]
fn unknown_nodes_without_a_frame_in_a_free_layout_cannot_become_markers() {
    let unknown = id(700);
    let inner = id(701);
    let mut source = article_with_wide_layout();
    source["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(unknown));
    source["nodes"][&unknown] = json!({ "type": "future-block", "children": [inner] });
    let mut inner_node = paragraph_node(&id(702), json!([{ "type": "text", "text": "inner" }]));
    inner_node["frames"] = json!({ "wide": frame(2000) });
    source["nodes"][&inner] = inner_node;

    let result = redaction_of(source, &targets(&[&unknown]));

    assert!(matches!(result, Err(RedactError::UnplaceableTarget(id)) if id.to_string() == unknown));
}

#[test]
fn a_reused_retirement_index_matches_fresh_plans() {
    for source in [article(), free_article()] {
        let document = parse(source);
        let index = RetirementIndex::new(&document);
        assert_eq!(index.positional_ids(), &document.positional_ids());
        let ids: Vec<Id> = document
            .positional_ids()
            .into_iter()
            .filter(|id| *id != document.root())
            .collect();
        let mut sets: Vec<BTreeSet<Id>> = ids.iter().map(|id| BTreeSet::from([*id])).collect();
        sets.push(ids.iter().copied().collect());
        sets.extend(ids.chunks(3).map(|chunk| chunk.iter().copied().collect()));
        for set in sets {
            let expected =
                RedactionPlan::new(&document, &RedactionTargets::Elements(set.clone())).unwrap();
            assert_eq!(index.retire(&set).unwrap(), expected, "targets {set:?}");
        }
        assert_eq!(
            index.retire(&BTreeSet::from([document.root()])),
            Err(RedactError::RootTargeted)
        );
    }
}

#[test]
fn removed_ids_are_the_replacements_of_every_removed_element() {
    let source = article_with_wide_layout();
    let before = parse(source.clone());
    assert_eq!(before.removed_ids(), BTreeSet::new());
    assert!(!before.is_fully_removed());

    for target in [TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE] {
        let outcome = redacted(source.clone(), &[target]);
        let fresh = id_of(&outcome.fresh(target));

        assert!(outcome.document.removed_ids().contains(&fresh), "{target}");
        assert!(!outcome.document.is_fully_removed(), "{target}");
    }
}

#[test]
fn text_stays_readable_until_all_its_parts_are_removed() {
    let mut source = article_with_wide_layout();
    let kept = source["nodes"][INTRO]["blocks"][0].clone();
    let other = text_node(SUB_PARAGRAPH, SECRET_SUB)["blocks"][0].clone();
    source["nodes"][INTRO]["blocks"] = json!([kept, other]);
    let paragraph = kept["id"].as_str().unwrap();

    let partly = redacted(source.clone(), &[paragraph]);
    let removed = partly.document.removed_ids();
    assert!(removed.contains(&id_of(&partly.fresh(paragraph))));
    assert!(!removed.contains(&id_of(SUB_PARAGRAPH)));
    assert!(!removed.contains(&id_of(INTRO)));

    let wholly = redacted(source, &[paragraph, SUB_PARAGRAPH]);
    assert!(wholly.document.removed_ids().contains(&id_of(INTRO)));
}

#[test]
fn whole_removals_and_fallback_documents_are_fully_removed() {
    for source in [article_with_wide_layout(), free_article()] {
        let outcome = redaction_of(source, &RedactionTargets::Everything).unwrap();
        assert!(outcome.document.is_fully_removed());
    }
    for kind in [DocumentKind::Article, DocumentKind::Profile] {
        assert!(
            redaction_fallback_document(kind)
                .unwrap()
                .is_fully_removed()
        );
    }
}

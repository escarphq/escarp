// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    ChangeId, ComparisonLimits, DraftStep, ErrorCode, IdMapping, RedactionPlan, RedactionTargets,
    RetirementIndex, compare_documents, limits::MAX_NODE_NAME_LENGTH, redact, remap_ids,
    revert_changes,
};
use serde_json::{Value, json};

use crate::{
    fixtures::*,
    redaction::{ids, redacted, redaction_of},
    redaction_drafts::{Setup, serialized},
    remap::id_of,
};

const NAME_SECRET: &str = "Photo of J. Doe's house";
const CHAPTER_SECRET: &str = "Chapter on J. Doe";
const CONNECTOR: &str = "00000000-0000-7000-8000-000000000e00";
const UNLIMITED: ComparisonLimits = ComparisonLimits {
    changes: usize::MAX,
    bytes: usize::MAX,
};

fn named_article() -> Value {
    let mut document = article();
    let nodes = &mut document["nodes"];
    nodes[HISTORY]["name"] = json!("Founding chapter");
    nodes[HISTORY_TEXT]["name"] = json!(NAME_SECRET);
    nodes[INTRO]["name"] = json!("Introduction");
    nodes[SHAPE]["name"] = json!("Backdrop");
    nodes[SHAPE]["locked"] = json!(true);
    document
}

fn doe_article() -> Value {
    let mut document = named_article();
    document["nodes"][HISTORY]["name"] = json!(CHAPTER_SECRET);
    document
}

fn elements(targets: &[&str]) -> RedactionTargets {
    RedactionTargets::Elements(ids(targets))
}

fn with_field(id: &str, field: &str, value: Value) -> Value {
    let mut document = article();
    document["nodes"][id][field] = value;
    document
}

fn compare_ids(from: &Value, to: &Value) -> Vec<String> {
    compare_documents(Some(&parse(from.clone())), &parse(to.clone()), UNLIMITED)
        .changes
        .iter()
        .map(|change| change.id.to_string())
        .collect()
}

fn presentation(id: &str) -> String {
    format!("node:{id}:presentation")
}

#[test]
fn round_trips_names_and_locks_in_canonical_form() {
    assert_eq!(round_trip(named_article()), named_article());
}

#[test]
fn omits_locks_that_are_false() {
    let unlocked = round_trip(with_field(SHAPE, "locked", json!(false)));

    assert_eq!(unlocked, article());
}

#[test]
fn accepts_names_up_to_the_limit() {
    let longest = "n".repeat(MAX_NODE_NAME_LENGTH);

    let document = round_trip(with_field(FIGURE, "name", json!(longest)));

    assert_eq!(document["nodes"][FIGURE]["name"], json!(longest));
}

#[test]
fn rejects_invalid_names_and_locks() {
    let too_long = "n".repeat(MAX_NODE_NAME_LENGTH + 1);
    for (id, field, value, code) in [
        (SHAPE, "name", json!("   "), ErrorCode::InvalidNode),
        (SHAPE, "name", json!("\u{200B}"), ErrorCode::InvalidNode),
        (
            SHAPE,
            "name",
            json!("\u{2060}\u{200D}"),
            ErrorCode::InvalidNode,
        ),
        (
            SHAPE,
            "name",
            json!("\u{FEFF} \u{3164}\u{FFA0}"),
            ErrorCode::InvalidNode,
        ),
        (
            SHAPE,
            "name",
            json!("\u{115F}\u{1160}\u{200C}\u{2800}"),
            ErrorCode::InvalidNode,
        ),
        (SHAPE, "name", json!("bell\u{7}"), ErrorCode::InvalidNode),
        (
            SHAPE,
            "name",
            json!("Jane\u{202E}eoD"),
            ErrorCode::InvalidNode,
        ),
        (
            SHAPE,
            "name",
            json!("Jane\u{202A}Doe"),
            ErrorCode::InvalidNode,
        ),
        (
            SHAPE,
            "name",
            json!("Jane\u{2066}Doe"),
            ErrorCode::InvalidNode,
        ),
        (SHAPE, "name", json!("Jane\u{2069}"), ErrorCode::InvalidNode),
        (
            SHAPE,
            "name",
            json!("Jane\u{2028}Doe"),
            ErrorCode::InvalidNode,
        ),
        (
            SHAPE,
            "name",
            json!("Jane\u{2029}Doe"),
            ErrorCode::InvalidNode,
        ),
        (SHAPE, "name", json!(7), ErrorCode::InvalidNode),
        (SHAPE, "name", json!(too_long), ErrorCode::LimitExceeded),
        (SHAPE, "locked", json!("yes"), ErrorCode::InvalidNode),
        (HISTORY, "locked", json!(1), ErrorCode::InvalidNode),
        (ARTICLE, "name", json!("Root"), ErrorCode::InvalidNode),
        (ARTICLE, "locked", json!(true), ErrorCode::InvalidNode),
    ] {
        assert_rejected(with_field(id, field, value), code);
    }
}

#[test]
fn markers_cannot_carry_names_or_locks() {
    for (field, value) in [("name", json!("Marker")), ("locked", json!(true))] {
        let mut document = article();
        document["nodes"][SHAPE] = json!({ "type": "redacted", field: value });

        assert_rejected(document, ErrorCode::InvalidNode);
    }
}

#[test]
fn names_of_unknown_nodes_are_unknown_content() {
    let base = with_element(article(), CONNECTOR, json!({ "type": "poll" }));
    let mut named = base.clone();
    named["nodes"][CONNECTOR]["name"] = json!("Poll");

    assert_unknown_content_needs_base(named, base);
}

#[test]
fn search_passages_never_contain_names() {
    let passages = parse(named_article()).text_passages();

    let text: String = passages
        .iter()
        .map(|passage| passage.text.as_str())
        .collect();
    for name in [NAME_SECRET, "Founding chapter", "Introduction", "Backdrop"] {
        assert!(!text.contains(name), "{name}");
    }
    assert_eq!(passages, parse(article()).text_passages());
}

#[test]
fn renames_and_locks_are_presentation_changes() {
    let from = named_article();
    let mut renamed = from.clone();
    renamed["nodes"][INTRO]["name"] = json!("Opening");
    let mut unlocked = from.clone();
    unlocked["nodes"][SHAPE]
        .as_object_mut()
        .unwrap()
        .remove("locked");

    assert_eq!(compare_ids(&from, &renamed), [presentation(INTRO)]);
    assert_eq!(compare_ids(&from, &unlocked), [presentation(SHAPE)]);
}

#[test]
fn reverts_a_rename_and_keeps_later_edits() {
    let from = named_article();
    let mut to = from.clone();
    to["nodes"][INTRO]["name"] = json!("Opening");
    let mut head = to.clone();
    head["nodes"][TITLE] = heading("Rhemon project");
    let selected: BTreeSet<ChangeId> = [presentation(INTRO).parse().unwrap()].into();

    let revert = revert_changes(
        &parse(head.clone()),
        &parse(from),
        &parse(to),
        Some(&selected),
    )
    .unwrap();

    let mut expected = head;
    expected["nodes"][INTRO]["name"] = json!("Introduction");
    assert_eq!(
        serde_json::to_value(revert.document.unwrap()).unwrap(),
        round_trip(expected)
    );
}

#[test]
fn markers_drop_names_and_locks() {
    let outcome = redacted(named_article(), &[SHAPE]);

    assert_eq!(outcome.node(SHAPE), &json!({ "type": "redacted" }));
    assert_eq!(outcome.node(INTRO)["name"], "Introduction");
}

#[test]
fn edited_nodes_and_their_ancestors_lose_their_names() {
    let outcome = redacted(named_article(), &[HISTORY_PARAGRAPH]);

    assert!(outcome.node(HISTORY_TEXT).get("name").is_none());
    assert!(outcome.node(HISTORY).get("name").is_none());
    assert_eq!(outcome.node(INTRO)["name"], "Introduction");
    assert_eq!(outcome.node(SHAPE)["name"], "Backdrop");
    assert_eq!(outcome.node(SHAPE)["locked"], true);
    assert!(!outcome.value.to_string().contains(NAME_SECRET));
}

#[test]
fn marked_headings_and_replaced_citations_clear_names_up_to_the_root() {
    let mut source = named_article();
    source["nodes"][HISTORY_HEADING]["name"] = json!("Heading label");
    source["nodes"][TITLE]["name"] = json!("Title label");

    let heading = redacted(source.clone(), &[HISTORY_HEADING]);
    assert!(heading.node(HISTORY_HEADING).get("name").is_none());
    assert!(heading.node(HISTORY).get("name").is_none());
    assert_eq!(heading.node(HISTORY_TEXT)["name"], NAME_SECRET);
    assert_eq!(heading.node(TITLE)["name"], "Title label");

    let citation = redacted(source, &[CITATION]);
    assert!(citation.node(INTRO).get("name").is_none());
    assert_eq!(citation.node(HISTORY)["name"], "Founding chapter");
}

#[test]
fn connectors_whose_description_is_cleared_lose_their_names() {
    let connector = |from: &str, to: &str| {
        json!({
            "type": "connector",
            "from": { "node": from },
            "to": { "node": to },
            "stroke": { "color": "#112233", "width": 2 },
            "alt": "relation",
            "name": "Relation label"
        })
    };
    let source = with_element(
        with_element(
            article_with_wide_layout(),
            CONNECTOR,
            connector(HISTORY_TEXT, FACTS),
        ),
        &id(0xe01),
        connector(FIGURE, FACTS),
    );

    let outcome = redacted(source, &[HISTORY_PARAGRAPH]);

    assert!(outcome.node(CONNECTOR).get("name").is_none());
    assert!(outcome.node(CONNECTOR).get("alt").is_none());
    assert_eq!(outcome.node(&id(0xe01))["name"], "Relation label");
}

fn renamed_head() -> Value {
    let mut head = named_article();
    head["nodes"][HISTORY_TEXT]["name"] = json!("Neutral label");
    head["nodes"][HISTORY_TEXT]["blocks"][0]["content"] = text_of("Corrected.");
    head
}

#[test]
fn redacted_names_never_return_through_comparisons_reverts_or_restores() {
    let older = named_article();
    let targets = RedactionTargets::Elements([id_of(HISTORY_PARAGRAPH)].into());
    let plan = RedactionPlan::new(&parse(older.clone()), &targets).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());
    let redacted_older = redact(&parse(older), &targets, &mapping).unwrap();
    let head = parse(remap_ids(&renamed_head(), &mapping));

    let comparison = compare_documents(Some(&redacted_older), &head, UNLIMITED);
    let changes = serde_json::to_string(&comparison).unwrap();
    assert!(!changes.contains(NAME_SECRET));
    assert!(changes.contains(&presentation(HISTORY_TEXT)));

    let selected: BTreeSet<ChangeId> = [presentation(HISTORY_TEXT).parse().unwrap()].into();
    let revert = revert_changes(&head, &redacted_older, &head, Some(&selected)).unwrap();
    let reverted = serde_json::to_value(revert.document.unwrap()).unwrap();
    assert!(!reverted.to_string().contains(NAME_SECRET));
    assert!(reverted["nodes"][HISTORY_TEXT].get("name").is_none());

    let restored = serde_json::to_string(&redacted_older).unwrap();
    assert!(!restored.contains(NAME_SECRET));
}

#[test]
fn drafts_equal_to_the_published_state_end_up_equal_to_the_head() {
    let setup = Setup::redacting(named_article(), &[HISTORY_PARAGRAPH]);

    let element_wise = setup.rewrite(&named_article(), DraftStep::ElementWise);
    let redaction = setup.rewrite(&named_article(), DraftStep::Redaction);

    assert_eq!(element_wise.step, DraftStep::ElementWise);
    assert_eq!(element_wise.document, setup.head);
    assert_eq!(redaction.step, DraftStep::Redaction);
    assert!(!serialized(&redaction).contains(NAME_SECRET));
}

#[test]
fn drafts_adopt_the_names_and_locks_of_the_head() {
    let mut clean = named_article();
    clean["nodes"][HISTORY_TEXT]["name"] = json!("Clean label");
    clean["nodes"][HISTORY_TEXT]["locked"] = json!(true);
    let setup = Setup::remapping(clean, &[HISTORY_TEXT]);

    let rewrite = setup.rewrite(&named_article(), DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    let value = serde_json::to_value(&rewrite.document).unwrap();
    let text = &value["nodes"][setup.fresh(HISTORY_TEXT).to_string()];
    assert_eq!(text["name"], "Clean label");
    assert_eq!(text["locked"], true);
    assert!(value["nodes"][HISTORY].get("name").is_none());
    assert_eq!(value["nodes"][INTRO]["name"], "Introduction");
    assert!(!value.to_string().contains(NAME_SECRET));
}

#[test]
fn drafts_lose_names_of_ancestors_around_rewritten_content() {
    let setup = Setup::redacting(article(), &[HISTORY_PARAGRAPH]);
    let mut draft = named_article();
    draft["nodes"][HISTORY]["name"] = json!("Draft chapter about J. Doe");

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    let json = serialized(&rewrite);
    assert!(!json.contains("J. Doe"));
    assert!(json.contains("Introduction"));
}

#[test]
fn plans_record_the_nodes_whose_names_redactions_clear() {
    let unnamed = |targets: RedactionTargets| {
        RedactionPlan::new(&parse(named_article()), &targets)
            .unwrap()
            .unnamed
    };

    assert_eq!(
        unnamed(elements(&[HISTORY_PARAGRAPH])),
        ids(&[HISTORY_TEXT, HISTORY])
    );
    assert_eq!(
        unnamed(elements(&[PAPER])),
        ids(&[INTRO, HISTORY_TEXT, HISTORY])
    );
    assert_eq!(unnamed(elements(&[HISTORY_HEADING])), ids(&[HISTORY]));
    assert_eq!(unnamed(elements(&[SHAPE])), ids(&[]));
    assert_eq!(unnamed(RedactionTargets::Everything), ids(&[]));
}

#[test]
fn nodes_citing_redacted_sources_lose_their_names() {
    let outcome = redacted(named_article(), &[PAPER]);

    assert!(outcome.node(INTRO).get("name").is_none());
    assert!(outcome.node(HISTORY_TEXT).get("name").is_none());
    assert!(outcome.node(HISTORY).get("name").is_none());
    assert_eq!(outcome.node(SHAPE)["name"], "Backdrop");
}

#[test]
fn documents_holding_names_are_not_fully_removed() {
    let outcome = redaction_of(named_article(), &RedactionTargets::Everything).unwrap();
    let mut named = outcome.value.clone();
    named["nodes"][outcome.fresh(TITLE)]["name"] = json!("Title label");

    assert!(outcome.document.is_fully_removed());
    assert!(!parse(named).is_fully_removed());
}

#[test]
fn reverting_a_redacted_revision_can_restore_names_of_its_unselected_parent() {
    let parent = named_article();
    let mut selected = named_article();
    selected["nodes"][TITLE] = heading("Rhemon project");
    let targets = elements(&[HISTORY_PARAGRAPH]);
    let plan = RedactionPlan::new(&parse(selected.clone()), &targets).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());
    let redacted_revision = redact(&parse(selected), &targets, &mapping).unwrap();
    let chosen: BTreeSet<ChangeId> = [presentation(HISTORY_TEXT).parse().unwrap()].into();

    let revert = revert_changes(
        &redacted_revision,
        &parse(parent),
        &redacted_revision,
        Some(&chosen),
    )
    .unwrap();

    let reverted = serde_json::to_value(revert.document.unwrap()).unwrap();
    assert!(
        serde_json::to_value(&redacted_revision).unwrap()["nodes"][HISTORY_TEXT]
            .get("name")
            .is_none()
    );
    assert_eq!(reverted["nodes"][HISTORY_TEXT]["name"], NAME_SECRET);
}

fn assert_recorded_names_cleared(setup: &Setup, draft: &Value) {
    for step in [DraftStep::ElementWise, DraftStep::Redaction] {
        let rewrite = setup.rewrite(draft, step);

        assert_eq!(rewrite.step, step);
        let json = serialized(&rewrite);
        assert!(!json.contains(CHAPTER_SECRET), "{step:?}");
        assert!(!json.contains(NAME_SECRET), "{step:?}");
        assert!(json.contains("Introduction"), "{step:?}");
    }
}

#[test]
fn drafts_without_the_redacted_content_lose_the_recorded_names() {
    let setup = Setup::redacting(doe_article(), &[HISTORY_PARAGRAPH]);
    let mut draft = doe_article();
    draft["nodes"][HISTORY_TEXT]["blocks"] = json!([{
        "type": "paragraph",
        "id": id(0xb01),
        "content": text_of("Rewritten in the draft.")
    }]);

    assert_eq!(setup.unnamed, ids(&[HISTORY_TEXT, HISTORY]));
    assert_recorded_names_cleared(&setup, &draft);
}

#[test]
fn drafts_that_moved_the_redacted_content_lose_the_recorded_names() {
    let setup = Setup::redacting(doe_article(), &[HISTORY_PARAGRAPH]);
    let mut draft = doe_article();
    draft["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING]);
    draft["nodes"][ARTICLE]["children"] =
        json!([TITLE, INTRO, HISTORY, HISTORY_TEXT, FIGURE, FACTS, SHAPE]);

    assert_recorded_names_cleared(&setup, &draft);
}

#[test]
fn every_node_a_redaction_rewrites_is_recorded() {
    let connector = json!({
        "type": "connector",
        "from": { "node": HISTORY_TEXT },
        "to": { "node": FACTS },
        "stroke": { "color": "#112233", "width": 2 },
        "alt": "relation"
    });
    let source = with_element(article_with_wide_layout(), CONNECTOR, connector);
    for target in [
        TITLE,
        INTRO,
        PARAGRAPH,
        LIST,
        LIST_ITEM,
        CITATION,
        HISTORY,
        HISTORY_HEADING,
        HISTORY_PARAGRAPH,
        HISTORY_CITATION,
        FIGURE,
        FACTS,
        FACT_ENTRY,
        SHAPE,
        BOOK,
        PAPER,
        CONNECTOR,
    ] {
        let outcome = redacted(source.clone(), &[target]);
        for (id, node) in source["nodes"].as_object().unwrap() {
            let unchanged = outcome.value["nodes"].get(id) == Some(node);
            if id == ARTICLE || unchanged || outcome.plan.retired.contains(&id_of(id)) {
                continue;
            }
            assert!(
                outcome.plan.unnamed.contains(&id_of(id)),
                "{target} rewrites {id}"
            );
        }
    }
}

const HEADING_SECRET: &str = "Heading about J. Doe";

fn doe_heading_article() -> Value {
    let mut document = doe_article();
    document["nodes"][HISTORY_HEADING]["name"] = json!(HEADING_SECRET);
    document
}

fn without_history() -> Value {
    let mut document = named_article();
    let nodes = document["nodes"].as_object_mut().unwrap();
    for id in [HISTORY, HISTORY_HEADING, HISTORY_TEXT] {
        nodes.remove(id);
    }
    document["nodes"][ARTICLE]["children"] = json!([TITLE, INTRO, FIGURE, FACTS, SHAPE]);
    document
}

fn assert_heading_names_cleared(setup: &Setup, steps: &[DraftStep]) {
    for &step in steps {
        let rewrite = setup.rewrite(&doe_heading_article(), step);

        assert_eq!(rewrite.step, step);
        let json = serialized(&rewrite);
        assert!(!json.contains(HEADING_SECRET), "{step:?}: {json}");
        assert!(!json.contains(CHAPTER_SECRET), "{step:?}: {json}");
    }
}

#[test]
fn drafts_lose_names_of_headings_the_head_no_longer_holds() {
    let setup = Setup::beside(
        &doe_heading_article(),
        &without_history(),
        &[HISTORY_HEADING],
    );

    assert_heading_names_cleared(&setup, &[DraftStep::ElementWise, DraftStep::Redaction]);
}

#[test]
fn drafts_lose_names_of_marked_nodes_without_the_recorded_set() {
    let setup = Setup {
        unnamed: BTreeSet::new(),
        ..Setup::beside(
            &doe_heading_article(),
            &without_history(),
            &[HISTORY_HEADING],
        )
    };

    assert_heading_names_cleared(&setup, &[DraftStep::ElementWise]);
}

#[test]
fn drafts_lose_names_when_everything_is_removed_and_the_head_lacks_the_heading() {
    let removed = parse(doe_heading_article());
    let plan = RedactionPlan::new(&removed, &RedactionTargets::Everything).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());
    let head = parse(remap_ids(&without_history(), &mapping));

    assert_heading_names_cleared(
        &Setup::of_plan(plan, mapping, head),
        &[DraftStep::ElementWise],
    );
}

#[test]
fn removed_sets_name_the_nodes_around_them_below_the_root() {
    let index = RetirementIndex::new(&parse(named_article()));

    assert_eq!(
        index.unnamed_around(&ids(&[HISTORY_PARAGRAPH])),
        ids(&[HISTORY_TEXT, HISTORY])
    );
    assert_eq!(
        index.unnamed_around(&ids(&[BOOK])),
        ids(&[HISTORY_TEXT, HISTORY])
    );
    assert_eq!(index.unnamed_around(&ids(&[TITLE])), ids(&[TITLE]));
}

const HEALED_SECRET: &str = "Notes on J. Doe";
const RELATION_GROUP: &str = "00000000-0000-7000-8000-000000000e01";

fn healing(published: Value, targets: &[&str]) -> Setup {
    Setup {
        unnamed: BTreeSet::new(),
        attached_connectors: BTreeSet::new(),
        connected_ends: BTreeSet::new(),
        ..Setup::redacting(published, targets)
    }
}

fn assert_healed(setup: &Setup, draft: &Value) {
    let rewrite = setup.rewrite(draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    let json = serialized(&rewrite);
    assert!(!json.contains(HEALED_SECRET), "{json}");
}

#[test]
fn healing_clears_names_of_nodes_that_already_held_a_marker() {
    let mut published = article();
    published["nodes"][INTRO]["blocks"][1]["items"][0]["content"] =
        json!([{ "type": "redaction" }]);
    let mut draft = published.clone();
    draft["nodes"][INTRO]["name"] = json!(HEALED_SECRET);

    assert_healed(&healing(published, &[PARAGRAPH]), &draft);
}

#[test]
fn healing_clears_names_of_nodes_citing_redacted_sources() {
    let mut draft = article();
    draft["nodes"][HISTORY_TEXT]["name"] = json!(HEALED_SECRET);

    assert_healed(&healing(article(), &[BOOK]), &draft);
}

fn relation(name: Option<&str>) -> Value {
    let mut connector = json!({
        "type": "connector",
        "from": { "node": HISTORY_TEXT },
        "to": { "node": FACTS },
        "stroke": { "color": "#112233", "width": 2 },
        "alt": "relation"
    });
    if let Some(name) = name {
        connector["name"] = json!(name);
    }
    connector
}

#[test]
fn healing_clears_names_of_attached_connectors() {
    let published = with_element(article_with_wide_layout(), CONNECTOR, relation(None));
    let draft = with_element(
        article_with_wide_layout(),
        CONNECTOR,
        relation(Some(HEALED_SECRET)),
    );

    assert_healed(&healing(published, &[HISTORY_PARAGRAPH]), &draft);
}

fn grouped_relation() -> Value {
    let mut document = with_element(article_with_wide_layout(), RELATION_GROUP, json!({}));
    document["nodes"][RELATION_GROUP] = json!({
        "type": "group",
        "name": HEALED_SECRET,
        "children": [CONNECTOR],
        "frames": { "wide": { "x": 40, "y": 900, "width": 600, "height": 80, "z": 20 } }
    });
    document["nodes"][CONNECTOR] = relation(None);
    document
}

#[test]
fn healing_clears_names_of_groups_around_affected_and_removed_connectors() {
    for target in [HISTORY_PARAGRAPH, HISTORY] {
        assert_healed(&healing(grouped_relation(), &[target]), &grouped_relation());
    }
}

#[test]
fn removed_sets_name_attached_connectors_and_their_groups() {
    let index = RetirementIndex::new(&parse(grouped_relation()));

    assert_eq!(
        index.unnamed_around(&ids(&[HISTORY_PARAGRAPH])),
        ids(&[HISTORY_TEXT, HISTORY, CONNECTOR, RELATION_GROUP])
    );
}

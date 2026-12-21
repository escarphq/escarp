// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    ChangeId, Comparison, ComparisonLimits, ConflictReason, Document, Revert, RevertStatus,
    compare_documents, revert_changes,
};
use serde_json::{Value, json};

use crate::fixtures::*;

const UNLIMITED: ComparisonLimits = ComparisonLimits {
    changes: usize::MAX,
    bytes: usize::MAX,
};

fn compare(from: &Value, to: &Value) -> Comparison {
    compare_documents(Some(&parse(from.clone())), &parse(to.clone()), UNLIMITED)
}

fn change_ids(from: &Value, to: &Value) -> Vec<String> {
    compare(from, to)
        .changes
        .iter()
        .map(|change| change.id.to_string())
        .collect()
}

fn revert(head: &Value, from: &Value, to: &Value, selected: Option<&[String]>) -> Revert {
    let selected = selected.map(|ids| {
        ids.iter()
            .map(|id| id.parse::<ChangeId>().unwrap())
            .collect::<BTreeSet<_>>()
    });
    revert_changes(
        &parse(head.clone()),
        &parse(from.clone()),
        &parse(to.clone()),
        selected.as_ref(),
    )
    .unwrap()
}

fn reverted(head: &Value, from: &Value, to: &Value, selected: Option<&[String]>) -> Value {
    let revert = revert(head, from, to, selected);
    let Some(document) = revert.document else {
        panic!("{:?}", revert.outcomes);
    };
    serde_json::to_value(document).unwrap()
}

fn conflicts(revert: &Revert) -> Vec<(String, ConflictReason)> {
    revert
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome.status {
            RevertStatus::Conflict(reason) => Some((outcome.id.to_string(), reason)),
            _ => None,
        })
        .collect()
}

fn change(id: &str, aspect: &str) -> String {
    format!("node:{id}:{aspect}")
}

fn canonical(document: &Value) -> Value {
    round_trip(document.clone())
}

fn set_heading(document: &mut Value, id: &str, text: &str) {
    document["nodes"][id]["content"] = heading(text)["content"].clone();
}

fn children<'a>(document: &'a mut Value, id: &str) -> &'a mut Vec<Value> {
    document["nodes"][id]["children"].as_array_mut().unwrap()
}

fn remove_child(document: &mut Value, parent: &str, id: &str) {
    children(document, parent).retain(|child| child != id);
}

fn add_text(document: &mut Value, parent: &str, position: usize, number: u32) -> String {
    let node = id(number);
    document["nodes"][&node] = paragraph_node(
        &id(number + 1),
        json!([{ "type": "text", "text": format!("Added {number}") }]),
    );
    children(document, parent).insert(position, json!(node));
    node
}

fn remove_history(document: &mut Value) {
    remove_child(document, ARTICLE, HISTORY);
    let nodes = document["nodes"].as_object_mut().unwrap();
    for id in [HISTORY, HISTORY_HEADING, HISTORY_TEXT] {
        nodes.remove(id);
    }
}

#[test]
fn equal_documents_have_no_changes() {
    assert!(change_ids(&article(), &article()).is_empty());
}

#[test]
fn describes_changed_text_by_words() {
    let mut to = article();
    set_heading(&mut to, HISTORY_HEADING, "Early history");

    let comparison = compare(&article(), &to);

    assert_eq!(
        serde_json::to_value(comparison).unwrap(),
        json!({
            "truncated": false,
            "changes": [{
                "id": change(HISTORY_HEADING, "content"),
                "action": "changed",
                "node_type": "heading",
                "section": { "node_id": HISTORY, "title": "Early history" },
                "before": heading("History"),
                "after": heading("Early history"),
                "text": [
                    { "operation": "delete", "kind": "text", "text": "History" },
                    { "operation": "insert", "kind": "text", "text": "Early history" }
                ],
                "truncated": false
            }]
        })
    );
}

#[test]
fn reports_formatting_only_changes_with_equal_text() {
    let mut to = article();
    to["nodes"][TITLE]["content"][0]["marks"] = json!([{ "type": "emphasis" }]);

    let comparison = compare(&article(), &to);

    assert_eq!(comparison.changes.len(), 1);
    assert_eq!(
        serde_json::to_value(&comparison.changes[0].text).unwrap(),
        json!([{ "operation": "equal", "kind": "text", "text": "Rhemon" }])
    );
}

#[test]
fn separates_content_presentation_and_structure() {
    let from = article_with_wide_layout();
    let mut to = from.clone();
    to["nodes"][FIGURE]["frames"]["wide"]["x"] = json!(80);
    to["nodes"][FIGURE]["alt"] = json!("A logo");
    to["nodes"][SHAPE]["fill"] = json!("#000000");
    remove_child(&mut to, ARTICLE, FIGURE);
    children(&mut to, ARTICLE).insert(1, json!(FIGURE));

    assert_eq!(
        change_ids(&from, &to),
        [
            change(FIGURE, "structure"),
            change(FIGURE, "content"),
            change(FIGURE, "presentation"),
            change(SHAPE, "presentation"),
        ]
    );
}

#[test]
fn lists_removed_elements_at_their_old_place() {
    let mut to = article();
    remove_history(&mut to);
    let added = add_text(&mut to, ARTICLE, 4, 300);
    set_heading(&mut to, TITLE, "Rhemon project");

    assert_eq!(
        change_ids(&article(), &to),
        [
            change(TITLE, "content"),
            change(HISTORY, "node"),
            change(HISTORY_HEADING, "node"),
            change(HISTORY_TEXT, "node"),
            change(&added, "node"),
        ]
    );
}

#[test]
fn reports_sources_and_unknown_fields() {
    let mut to = article();
    to["sources"][BOOK]["csl"]["title"] = json!("A Longer History");
    to["nodes"][SHAPE]["later"] = json!(1);
    to["later"] = json!({ "field": true });

    assert_eq!(
        change_ids(&article(), &to),
        [
            change(SHAPE, "unknown"),
            format!("source:{BOOK}"),
            "document".to_owned(),
        ]
    );
}

#[test]
fn the_first_revision_only_adds() {
    let comparison = compare_documents(None, &parse(article()), UNLIMITED);

    assert_eq!(comparison.changes.len(), 9 + 2);
    assert!(
        comparison
            .changes
            .iter()
            .all(|change| change.before.is_none() && change.after.is_some())
    );
}

#[test]
fn stops_at_the_limits() {
    let to = parse(article());
    let by_count = compare_documents(
        None,
        &to,
        ComparisonLimits {
            changes: 3,
            bytes: usize::MAX,
        },
    );
    let by_size = compare_documents(
        None,
        &to,
        ComparisonLimits {
            changes: usize::MAX,
            bytes: 500,
        },
    );

    assert!(by_count.truncated);
    assert_eq!(by_count.changes.len(), 3);
    assert!(!by_size.truncated);
    assert!(by_size.changes.iter().any(|change| change.truncated));
    assert_eq!(
        by_size.changes.len(),
        compare_documents(None, &to, UNLIMITED).changes.len()
    );
}

#[test]
fn a_large_change_never_hides_the_others() {
    let mut to = article();
    set_heading(&mut to, TITLE, &"Rhemon ".repeat(40));
    set_heading(&mut to, HISTORY_HEADING, "Past");

    let comparison = compare_documents(
        Some(&parse(article())),
        &parse(to),
        ComparisonLimits {
            changes: usize::MAX,
            bytes: 600,
        },
    );

    let [large, small] = comparison.changes.as_slice() else {
        panic!("{comparison:?}");
    };
    assert!(!comparison.truncated);
    assert!(large.truncated);
    assert_eq!(large.id.to_string(), change(TITLE, "content"));
    assert!(large.before.is_none() && large.after.is_none() && large.text.is_none());
    assert!(!small.truncated);
    assert!(small.after.is_some());
}

#[test]
fn reverts_one_change_and_keeps_later_edits() {
    let from = article();
    let mut to = from.clone();
    set_heading(&mut to, HISTORY_HEADING, "Vandalized");
    to["nodes"][FIGURE]["alt"] = json!("Better description");
    let mut head = to.clone();
    let added = add_text(&mut head, HISTORY, 2, 300);
    set_heading(&mut head, TITLE, "Rhemon encyclopedia");

    let result = reverted(
        &head,
        &from,
        &to,
        Some(&[change(HISTORY_HEADING, "content")]),
    );

    let mut expected = head.clone();
    set_heading(&mut expected, HISTORY_HEADING, "History");
    assert_eq!(result, canonical(&expected));
    assert!(result["nodes"][&added].is_object());
}

#[test]
fn refuses_to_overwrite_a_later_edit_of_the_same_text() {
    let from = article();
    let mut to = from.clone();
    set_heading(&mut to, HISTORY_HEADING, "Second");
    set_heading(&mut to, TITLE, "Changed too");
    let mut head = to.clone();
    set_heading(&mut head, HISTORY_HEADING, "Third");

    let revert = revert(&head, &from, &to, None);

    assert!(revert.document.is_none());
    assert_eq!(
        conflicts(&revert),
        [(
            change(HISTORY_HEADING, "content"),
            ConflictReason::ChangedSince
        )]
    );
}

#[test]
fn a_change_that_is_already_undone_is_unchanged() {
    let from = article();
    let mut to = from.clone();
    set_heading(&mut to, TITLE, "Changed");

    let revert = revert(&from, &from, &to, None);

    assert!(revert.document.is_none());
    assert_eq!(revert.outcomes[0].status, RevertStatus::Unchanged);
}

#[test]
fn brings_back_a_removed_section_between_its_neighbours() {
    let from = article();
    let mut to = from.clone();
    remove_history(&mut to);
    let mut head = to.clone();
    let added = add_text(&mut head, ARTICLE, 1, 300);

    let result = reverted(&head, &from, &to, None);

    assert_eq!(
        result["nodes"][ARTICLE]["children"],
        json!([TITLE, added, INTRO, HISTORY, FIGURE, FACTS, SHAPE])
    );
    assert_eq!(
        result["nodes"][HISTORY]["children"],
        json!([HISTORY_HEADING, HISTORY_TEXT])
    );
}

#[test]
fn a_removed_element_needs_its_section() {
    let from = article();
    let mut to = from.clone();
    remove_history(&mut to);

    let revert = revert(&to, &from, &to, Some(&[change(HISTORY_TEXT, "node")]));

    assert_eq!(
        conflicts(&revert),
        [(
            change(HISTORY_TEXT, "node"),
            ConflictReason::DependentChange
        )]
    );
}

#[test]
fn does_not_remove_a_section_with_later_content() {
    let from = {
        let mut document = article();
        remove_history(&mut document);
        document
    };
    let to = article();
    let mut head = to.clone();
    add_text(&mut head, HISTORY, 2, 300);

    let revert = revert(&head, &from, &to, None);

    assert!(revert.document.is_none());
    assert_eq!(
        conflicts(&revert),
        [
            (change(HISTORY, "node"), ConflictReason::ChangedSince),
            (
                change(HISTORY_HEADING, "node"),
                ConflictReason::InvalidResult
            ),
            (change(HISTORY_TEXT, "node"), ConflictReason::InvalidResult),
        ]
    );
}

#[test]
fn a_missing_target_section_is_a_conflict() {
    let from = article();
    let mut to = from.clone();
    remove_child(&mut to, HISTORY, HISTORY_TEXT);
    children(&mut to, ARTICLE).push(json!(HISTORY_TEXT));
    set_heading(&mut to, TITLE, "Vandalized");
    let mut head = to.clone();
    remove_child(&mut head, ARTICLE, HISTORY);
    for id in [HISTORY, HISTORY_HEADING] {
        head["nodes"].as_object_mut().unwrap().remove(id);
    }

    let everything = revert(&head, &from, &to, None);
    assert_eq!(
        conflicts(&everything),
        [(
            change(HISTORY_TEXT, "structure"),
            ConflictReason::MissingParent
        )]
    );

    let title = revert(&head, &from, &to, Some(&[change(TITLE, "content")]));
    assert!(conflicts(&title).is_empty());
}

#[test]
fn shortens_section_titles() {
    let mut from = article();
    set_heading(&mut from, HISTORY_HEADING, &"a".repeat(100_000));
    let mut to = from.clone();
    to["nodes"][HISTORY_TEXT]["blocks"][0]["content"] = json!([{ "type": "text", "text": "New" }]);

    let comparison = compare(&from, &to);

    let section = comparison.changes[0].section.as_ref().unwrap();
    assert_eq!(section.title, "a".repeat(300));
}

#[test]
fn a_change_of_a_redacted_element_is_a_conflict() {
    let from = article();
    let mut to = from.clone();
    to["nodes"][FIGURE]["alt"] = json!("Changed");
    let mut head = to.clone();
    head["nodes"][FIGURE] = json!({ "type": "redacted" });

    let revert = revert(&head, &from, &to, None);

    assert_eq!(
        conflicts(&revert),
        [(change(FIGURE, "content"), ConflictReason::Redacted)]
    );
}

#[test]
fn never_replaces_later_text_with_a_redacted_placeholder() {
    let mut from = article();
    from["nodes"][HISTORY_TEXT]["blocks"][0]["content"] = json!([
        { "type": "redaction" },
        { "type": "text", "text": " and more." }
    ]);
    let head = article();

    let reworded = revert(&head, &from, &head, None);
    let mut without_section = article();
    remove_history(&mut without_section);
    let removed = revert(&without_section, &from, &without_section, None);

    assert!(reworded.document.is_none());
    assert_eq!(
        conflicts(&reworded),
        [(change(HISTORY_TEXT, "content"), ConflictReason::Redacted)]
    );
    assert!(removed.document.is_none());
    assert!(
        conflicts(&removed).contains(&(change(HISTORY_TEXT, "node"), ConflictReason::Redacted))
    );
}

#[test]
fn never_brings_back_redacted_elements_or_sources() {
    let mut from = article();
    from["nodes"][FIGURE] = json!({ "type": "redacted" });
    from["sources"][BOOK] = json!({ "redacted": true });
    let head = article();

    let revert = revert(&head, &from, &head, None);

    let conflicts = conflicts(&revert);
    assert!(conflicts.contains(&(change(FIGURE, "node"), ConflictReason::Redacted)));
    assert!(conflicts.contains(&(format!("source:{BOOK}"), ConflictReason::Redacted)));
}

#[test]
fn keeps_a_placeholder_that_the_current_text_still_contains() {
    let mut from = article();
    from["nodes"][HISTORY_TEXT]["blocks"][0]["content"] = json!([
        { "type": "text", "text": "Before " },
        { "type": "redaction" }
    ]);
    let mut to = from.clone();
    to["nodes"][HISTORY_TEXT]["blocks"][0]["content"][0]["text"] = json!("After ");

    assert_eq!(reverted(&to, &from, &to, None), canonical(&from));
}

#[test]
fn a_source_that_is_still_cited_stays() {
    let mut from = article();
    from["sources"].as_object_mut().unwrap().remove(BOOK);
    from["nodes"][HISTORY_TEXT]["blocks"][0]["content"][1]["sources"] = json!([PAPER]);
    let to = article();
    let mut head = to.clone();
    head["nodes"][INTRO]["blocks"][0]["content"] =
        json!([{ "type": "citation", "id": CITATION, "sources": [BOOK] }]);

    let revert = revert(&head, &from, &to, None);

    assert_eq!(
        conflicts(&revert),
        [(format!("source:{BOOK}"), ConflictReason::DependentChange)]
    );
}

#[test]
fn a_change_without_effect_is_unchanged() {
    let mut from = article();
    let first = add_text(&mut from, ARTICLE, 1, 100);
    let second = add_text(&mut from, ARTICLE, 2, 110);
    let mut to = from.clone();
    let moved = children(&mut to, ARTICLE);
    moved.retain(|child| *child != first && *child != second);
    moved.extend([json!(first), json!(second)]);

    let revert = revert(&to, &from, &to, Some(&[change(&second, "structure")]));

    assert!(revert.document.is_none());
    assert_eq!(revert.outcomes[0].status, RevertStatus::Unchanged);
}

#[test]
fn undoes_a_change_from_text_to_a_group() {
    let from = article();
    let mut to = from.clone();
    to["nodes"][INTRO] = json!({ "type": "group", "children": [] });

    assert_eq!(reverted(&to, &from, &to, None), canonical(&from));
}

#[test]
fn a_source_cannot_be_removed_without_its_citation() {
    let mut from = article();
    from["sources"].as_object_mut().unwrap().remove(BOOK);
    from["nodes"][HISTORY_TEXT]["blocks"][0]["content"][1]["sources"] = json!([PAPER]);
    let to = article();

    let revert = revert(&to, &from, &to, Some(&[format!("source:{BOOK}")]));

    assert!(revert.document.is_none());
    assert_eq!(
        conflicts(&revert),
        [(format!("source:{BOOK}"), ConflictReason::DependentChange)]
    );
}

#[test]
fn rejects_changes_the_revision_does_not_contain() {
    let document = parse(article());
    let selected = BTreeSet::from([change(TITLE, "content").parse().unwrap()]);

    assert!(revert_changes(&document, &document, &document, Some(&selected)).is_err());
}

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % limit
    }
}

fn containers(document: &Value) -> Vec<String> {
    document["nodes"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, node)| node["children"].is_array())
        .map(|(id, _)| id.clone())
        .collect()
}

fn edit_randomly(document: &mut Value, random: &mut Random, number: u32) {
    let containers = containers(document);
    let container = containers[random.below(containers.len())].clone();
    let length = children(document, &container).len();
    match random.below(5) {
        0 => {
            let position = 1.min(length) + random.below(length.max(1));
            add_text(document, &container, position, number);
        }
        1 => {
            let group = id(number);
            document["nodes"][&group] = json!({ "type": "group", "children": [] });
            children(document, ARTICLE).push(json!(group));
        }
        2 if length > 1 => {
            let moved = children(document, &container).remove(1 + random.below(length - 1));
            let target = if document["nodes"][moved.as_str().unwrap()]["children"].is_array() {
                ARTICLE.to_owned()
            } else {
                containers[random.below(containers.len())].clone()
            };
            let siblings = children(document, &target);
            let position = 1.min(siblings.len()) + random.below(siblings.len().max(1));
            siblings.insert(position.min(siblings.len()), moved);
        }
        3 if length > 1 => {
            let removed = children(document, &container)[1 + random.below(length - 1)].clone();
            let removed = removed.as_str().unwrap();
            if !document["nodes"][removed]["children"].is_array() {
                remove_child(document, &container, removed);
                document["nodes"].as_object_mut().unwrap().remove(removed);
            }
        }
        _ => set_heading(document, HISTORY_HEADING, &format!("Heading {number}")),
    }
}

#[test]
fn undoing_every_change_restores_the_previous_document() {
    for seed in 0..400 {
        let mut random = Random(seed);
        let mut from = article();
        for step in 0..random.below(6) {
            edit_randomly(
                &mut from,
                &mut random,
                1_000 + 2 * u32::try_from(step).unwrap(),
            );
        }
        let mut to = from.clone();
        for step in 0..1 + random.below(8) {
            edit_randomly(
                &mut to,
                &mut random,
                2_000 + 2 * u32::try_from(step).unwrap(),
            );
        }
        if canonical(&from) == canonical(&to) {
            continue;
        }

        assert_eq!(
            reverted(&to, &from, &to, None),
            canonical(&from),
            "seed {seed}"
        );
    }
}

#[test]
fn independent_later_changes_survive_every_revert() {
    let mut reverts = 0;
    for seed in 0..400 {
        let mut random = Random(seed);
        let from = article();
        let mut to = from.clone();
        edit_randomly(&mut to, &mut random, 2_000);
        edit_randomly(&mut to, &mut random, 2_002);
        let mut head = to.clone();
        let mut later = Vec::new();
        for number in [3_000, 3_002] {
            let containers = containers(&head);
            let container = containers[random.below(containers.len())].clone();
            let position = 1.min(children(&mut head, &container).len());
            later.push(add_text(&mut head, &container, position, number));
        }
        let revert = revert(&head, &from, &to, None);
        let Some(document) = revert.document else {
            continue;
        };
        reverts += 1;
        let result: Document = document;
        for id in &later {
            assert!(
                result.nodes().contains_key(&id.parse().unwrap()),
                "seed {seed}"
            );
        }
    }
    assert!(reverts > 100, "{reverts}");
}

fn platonic_solids() -> Value {
    serde_json::from_str(include_str!(
        "../../../rhemon_app/src/lib/fixtures/documents/platonic-solids.json"
    ))
    .unwrap()
}

fn solid(number: u32) -> String {
    format!("01a2a000-0000-7000-8000-{number:012x}")
}

fn segments(from: &Value, to: &Value) -> Value {
    let comparison = compare(from, to);
    assert_eq!(comparison.changes.len(), 1);
    serde_json::to_value(&comparison.changes[0].text).unwrap()
}

fn changed_segments(from: &Value, to: &Value) -> Vec<Value> {
    let segments = segments(from, to);
    let segments = segments.as_array().unwrap().iter();
    segments
        .filter(|segment| segment["operation"] != "equal")
        .cloned()
        .collect()
}

#[test]
fn separates_the_design_of_elements_from_their_content() {
    let from = platonic_solids();
    let mut to = from.clone();
    let nodes = &mut to["nodes"];
    nodes[&solid(4)]["lines"] = json!({ "show": "outline" });
    nodes[&solid(4)]["headerRows"] = json!(1);
    nodes[&solid(5)]["legend"] = json!("bottom");
    nodes[&solid(5)]["title"] = json!("Platonic solids");
    nodes[&solid(7)]["style"] = json!({ "radius": 4 });
    nodes[&solid(10)]["route"] = json!("elbow");

    assert_eq!(
        change_ids(&from, &to),
        [
            change(&solid(4), "content"),
            change(&solid(4), "presentation"),
            change(&solid(5), "content"),
            change(&solid(5), "presentation"),
            change(&solid(7), "presentation"),
            change(&solid(10), "presentation"),
        ]
    );
    assert_eq!(reverted(&to, &from, &to, None), canonical(&from));
}

#[test]
fn describes_changed_cells_series_and_formulas() {
    let from = platonic_solids();

    let mut to = from.clone();
    to["nodes"][&solid(4)]["rows"][1]["cells"][0]["content"][0]["text"] = json!("Sides");
    assert_eq!(
        changed_segments(&from, &to),
        [
            json!({ "operation": "delete", "kind": "text", "text": "Faces" }),
            json!({ "operation": "insert", "kind": "text", "text": "Sides" }),
        ]
    );

    let mut to = from.clone();
    to["nodes"][&solid(5)]["categories"][0] = json!("Pyramid");
    assert_eq!(
        changed_segments(&from, &to),
        [
            json!({ "operation": "delete", "kind": "text", "text": "Tetrahedron" }),
            json!({ "operation": "insert", "kind": "text", "text": "Pyramid" }),
        ]
    );

    let mut to = from.clone();
    to["nodes"][&solid(6)]["tex"] = json!("x = 1");
    assert!(!changed_segments(&from, &to).is_empty());
}

#[test]
fn compares_formulas_in_text_as_a_whole() {
    let text = |tex: &str| {
        let mut document = article();
        document["nodes"][HISTORY_TEXT]["blocks"][0]["content"] =
            json!([{ "type": "math", "tex": tex, "alt": "energy" }]);
        document
    };

    assert_eq!(
        segments(&text("E = m"), &text("E = mc^2")),
        json!([
            { "operation": "delete", "kind": "math", "tex": "E = m", "alt": "energy" },
            { "operation": "insert", "kind": "math", "tex": "E = mc^2", "alt": "energy" }
        ])
    );
}

#[test]
fn compares_the_attribution_of_quotes() {
    let quote = |attribution: &str| {
        let mut document = article();
        let block = &mut document["nodes"][HISTORY_TEXT]["blocks"][0];
        block["type"] = json!("quote");
        block["attribution"] = json!([{ "type": "text", "text": attribution }]);
        document
    };

    assert_eq!(
        changed_segments(&quote("Socrates"), &quote("Plato")),
        [
            json!({ "operation": "delete", "kind": "text", "text": "Socrates" }),
            json!({ "operation": "insert", "kind": "text", "text": "Plato" }),
        ]
    );
}

#[test]
fn brings_back_removed_elements_with_their_design() {
    let from = platonic_solids();
    let mut to = from.clone();
    for number in [4, 5, 6, 7, 10] {
        remove_child(&mut to, &solid(1), &solid(number));
        to["nodes"].as_object_mut().unwrap().remove(&solid(number));
    }
    assert_eq!(reverted(&to, &from, &to, None), canonical(&from));
}

#[test]
fn keeps_an_element_that_a_later_connector_links() {
    let from = article_with_wide_layout();
    let mut to = from.clone();
    let added = add_text(&mut to, ARTICLE, 1, 300);
    to["nodes"][&added]["frames"] =
        json!({ "wide": { "x": 40, "y": 900, "width": 600, "height": 80, "z": 9 } });
    let connector = json!({
        "type": "connector",
        "from": { "node": added },
        "to": { "node": FACTS },
        "stroke": { "color": "#112233", "width": 2 }
    });
    let head = with_element(to.clone(), &id(400), connector);

    let revert = revert(&head, &from, &to, Some(&[change(&added, "node")]));

    assert_eq!(
        conflicts(&revert),
        [(change(&added, "node"), ConflictReason::DependentChange)]
    );
}

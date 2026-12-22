// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    Breakpoint, CanvasKey, DraftStep, ErrorCode, PassageRole, RedactionTargets, redact_draft,
    remap_ids,
};
use serde_json::{Value, json};

use crate::{
    fixtures::*,
    redaction::{assert_secret_gone, ids, redacted, redaction_of},
    redaction_drafts::{Setup, serialized},
    remap::{fresh, id_of, mapping_of},
};

const CONNECTOR: &str = "00000000-0000-7000-8000-000000000f00";
const OTHER_CONNECTOR: &str = "00000000-0000-7000-8000-000000000f01";
const TABLE: &str = "00000000-0000-7000-8000-000000000f02";
const CELL: &str = "00000000-0000-7000-8000-000000000f03";
const EMPTY_CELL: &str = "00000000-0000-7000-8000-000000000f04";
const GROUP: &str = "00000000-0000-7000-8000-000000000f05";
const INNER_GROUP: &str = "00000000-0000-7000-8000-000000000f06";
const GROUP_SHAPE: &str = "00000000-0000-7000-8000-000000000f07";
const GROUP_TEXT: &str = "00000000-0000-7000-8000-000000000f08";
const GROUP_PARAGRAPH: &str = "00000000-0000-7000-8000-000000000f09";
const GROUP_FACTS: &str = "00000000-0000-7000-8000-000000000f0a";
const GROUP_ENTRY: &str = "00000000-0000-7000-8000-000000000f0b";
const COPIED_CONNECTOR: &str = "00000000-0000-7000-8000-000000000f0c";
const SECRET: &str = "secret relation";

fn connector(from: &str, to: &str) -> Value {
    json!({
        "type": "connector",
        "from": { "node": from, "side": "right" },
        "to": { "node": to },
        "route": "elbow",
        "stroke": { "color": "#112233", "width": 2.5, "line": "dashed" },
        "start": "circle",
        "end": "arrow",
        "z": -3,
        "alt": SECRET
    })
}

fn with_connector(connector: Value) -> Value {
    with_element(article_with_wide_layout(), CONNECTOR, connector)
}

fn changed(change: impl FnOnce(&mut Value)) -> Value {
    let mut connector = connector(FIGURE, FACTS);
    change(&mut connector);
    with_connector(connector)
}

fn holds(document: &Value, id: &str) -> bool {
    document.to_string().contains(id)
}

#[test]
fn round_trips_connectors_in_canonical_form() {
    let document = with_connector(connector(FIGURE, FACTS));
    assert_eq!(round_trip(document.clone()), document);

    let minimal = json!({
        "type": "connector",
        "from": { "node": FIGURE },
        "to": { "node": FACTS },
        "stroke": { "color": "#112233", "width": 2 }
    });
    let mut defaults = minimal.clone();
    defaults["z"] = json!(0);
    defaults["alt"] = json!("");
    assert_eq!(
        round_trip(with_connector(defaults))["nodes"][CONNECTOR],
        minimal
    );
}

#[test]
fn rejects_invalid_connectors() {
    let changes: [fn(&mut Value); 13] = [
        |connector| connector["from"] = json!(FIGURE),
        |connector| connector["from"]["side"] = json!("center"),
        |connector| connector["route"] = json!("straight"),
        |connector| connector["stroke"] = json!(null),
        |connector| connector["stroke"]["width"] = json!(201),
        |connector| connector["stroke"]["line"] = json!("solid"),
        |connector| connector["stroke"]["color"] = json!("red"),
        |connector| connector["end"] = json!("none"),
        |connector| connector["z"] = json!(10_001),
        |connector| connector["alt"] = json!(" "),
        |connector| connector["to"]["node"] = json!(FIGURE),
        |connector| connector["to"]["node"] = json!(id(999)),
        |connector| connector["to"]["node"] = json!(HISTORY),
    ];
    for change in changes {
        assert_rejected(changed(change), ErrorCode::InvalidConnector);
    }
    assert_rejected(
        changed(|connector| {
            connector["frames"] =
                json!({ "wide": { "x": 0, "y": 0, "width": 9, "height": 9, "z": 0 } });
        }),
        ErrorCode::InvalidFrame,
    );
    assert_rejected(
        changed(|connector| connector["to"]["node"] = json!("facts")),
        ErrorCode::InvalidId,
    );
}

#[test]
fn connects_every_placeable_and_unknown_node_but_no_connector() {
    for end in [TITLE, HISTORY_HEADING, INTRO, FIGURE, SHAPE] {
        parse(with_connector(connector(end, FACTS)));
    }
    let widget = with_element(
        with_connector(connector(FIGURE, &id(100))),
        &id(100),
        json!({ "type": "widget" }),
    );
    parse(widget);
    assert_rejected(
        with_element(
            with_connector(connector(FIGURE, FACTS)),
            OTHER_CONNECTOR,
            connector(CONNECTOR, FIGURE),
        ),
        ErrorCode::InvalidConnector,
    );
}

#[test]
fn connectors_never_change_canvas_heights() {
    let key = CanvasKey {
        container: ARTICLE.parse().unwrap(),
        breakpoint: Breakpoint::Wide,
    };
    let document = parse(changed(|connector| {
        connector["stroke"]["width"] = json!(200);
    }));

    assert_eq!(
        document.canvas_heights().get(&key),
        parse(article_with_wide_layout()).canvas_heights().get(&key)
    );
}

#[test]
fn reads_only_described_connectors() {
    let described = parse(with_connector(connector(FIGURE, FACTS)));
    let (id, _) = described.reading_order().last().unwrap();
    assert_eq!(id.to_string(), CONNECTOR);
    let passage = described.text_passages().pop().unwrap();
    assert_eq!(passage.role, PassageRole::AlternativeText);
    assert_eq!(passage.text, SECRET);

    let decorative = parse(changed(|connector| connector["alt"] = json!("")));
    assert!(
        decorative
            .reading_order()
            .all(|(id, _)| id.to_string() != CONNECTOR)
    );
}

#[test]
fn accepts_unknown_connector_fields_only_from_the_base() {
    let base = with_connector(connector(FIGURE, FACTS));
    let changes: [fn(&mut Value); 4] = [
        |connector| connector["label"] = json!("uses"),
        |connector| connector["from"]["offset"] = json!(0.5),
        |connector| connector["to"]["offset"] = json!(0.5),
        |connector| connector["stroke"]["cap"] = json!("round"),
    ];
    for change in changes {
        assert_unknown_content_needs_base(changed(change), base.clone());
    }
    assert_unknown_content_needs_base(
        changed(|connector| connector["to"]["offset"] = json!(0.5)),
        changed(|connector| connector["from"]["offset"] = json!(0.5)),
    );
}

#[test]
fn connectors_stay_attached_to_markers_without_their_description() {
    let source = changed(|connector| {
        connector["label"] = json!(SECRET);
        connector["from"]["label"] = json!(SECRET);
        connector["to"]["label"] = json!(SECRET);
        connector["stroke"]["label"] = json!(SECRET);
    });

    for end in [FIGURE, FACTS] {
        let outcome = redacted(source.clone(), &[end]);

        let mut expected = connector(&outcome.fresh(FIGURE), &outcome.fresh(FACTS));
        expected.as_object_mut().unwrap().remove("alt");
        assert_eq!(outcome.node(CONNECTOR), &expected);
        assert!(outcome.plan.retired.contains(&id_of(end)));
        assert!(!outcome.plan.retired.contains(&id_of(CONNECTOR)));
    }
    let heading = redacted(
        with_connector(connector(HISTORY_HEADING, FACTS)),
        &[HISTORY_HEADING],
    );
    assert_secret_gone(&heading, SECRET);
}

#[test]
fn connectors_lose_their_description_when_an_end_loses_all_its_content() {
    let table = json!({
        "type": "table",
        "columns": [{}, {}],
        "rows": [{ "cells": [
            { "id": CELL, "content": text_of("Cell") }, { "id": EMPTY_CELL, "content": [] }
        ] }]
    });
    for (end, element) in [
        (HISTORY_TEXT, HISTORY_PARAGRAPH),
        (FACTS, FACT_ENTRY),
        (TABLE, CELL),
    ] {
        let source = with_element(
            with_element(article(), TABLE, table.clone()),
            CONNECTOR,
            connector(end, FIGURE),
        );

        let outcome = redacted(source, &[element]);

        assert_ne!(outcome.node(end)["type"], "redacted", "{end}");
        assert_secret_gone(&outcome, SECRET);
    }
}

#[test]
fn connectors_keep_their_description_while_their_ends_hold_content() {
    let outcome = redacted(
        with_connector(connector(FIGURE, INTRO)),
        &[SHAPE, PARAGRAPH],
    );

    assert_eq!(outcome.node(CONNECTOR), &connector(FIGURE, INTRO));
}

#[test]
fn connectors_lose_their_description_when_a_group_loses_all_its_content() {
    let mut source = with_element(
        article(),
        GROUP,
        json!({ "type": "group", "children": [GROUP_SHAPE, INNER_GROUP] }),
    );
    source["nodes"][GROUP_SHAPE] = article()["nodes"][SHAPE].clone();
    source["nodes"][INNER_GROUP] =
        json!({ "type": "group", "children": [GROUP_TEXT, GROUP_FACTS] });
    source["nodes"][GROUP_TEXT] = paragraph_node(GROUP_PARAGRAPH, text_of("text"));
    source["nodes"][GROUP_FACTS] = json!({
        "type": "facts",
        "entries": [{ "id": GROUP_ENTRY, "label": text_of("Label"), "value": text_of("Value") }]
    });
    let source = with_element(source, CONNECTOR, connector(GROUP, FIGURE));

    for partly in [GROUP_SHAPE, GROUP_PARAGRAPH, GROUP_FACTS] {
        let outcome = redacted(source.clone(), &[partly]);
        assert_eq!(outcome.node(CONNECTOR)["alt"], SECRET, "{partly}");
    }
    for facts in [GROUP_ENTRY, GROUP_FACTS] {
        let outcome = redacted(source.clone(), &[GROUP_PARAGRAPH, facts]);
        assert_eq!(outcome.node(GROUP)["type"], "group");
        assert_secret_gone(&outcome, SECRET);
    }
}

#[test]
fn connectors_disappear_with_the_nodes_they_were_attached_to() {
    let source = with_connector(connector(FIGURE, HISTORY_TEXT));

    let outcome = redacted(source, &[HISTORY]);

    assert!(outcome.plan.retired.contains(&id_of(CONNECTOR)));
    assert!(!holds(&outcome.value, CONNECTOR));
    assert!(!holds(&outcome.value, &outcome.fresh(CONNECTOR)));
    assert_secret_gone(&outcome, SECRET);
    assert_eq!(outcome.node(FIGURE)["type"], "figure");
}

#[test]
fn targeted_connectors_are_removed_without_a_marker() {
    let source = with_connector(connector(FIGURE, FACTS));

    let single = redacted(source.clone(), &[CONNECTOR]);
    assert_eq!(single.plan.retired, ids(&[CONNECTOR]));
    assert_eq!(single.value, article_with_wide_layout());

    let everything = redaction_of(source, &RedactionTargets::Everything).unwrap();
    assert!(everything.document.is_fully_removed());
    assert_secret_gone(&everything, SECRET);
}

#[test]
fn draft_redactions_remove_loose_connectors() {
    let document = parse(with_connector(connector(FIGURE, HISTORY_TEXT)));
    let mapping = mapping_of(&document);

    let result = redact_draft(
        &document,
        &RedactionTargets::Elements([id_of(HISTORY)].into()),
        &mapping,
    )
    .unwrap();

    assert_eq!(result.nodes().len(), 7);
    assert!(result.node(id_of(&fresh(&mapping, CONNECTOR))).is_none());
}

#[test]
fn remap_rewrites_both_ends() {
    let original = with_connector(connector(FIGURE, FACTS));
    let mapping = mapping_of(&parse(original.clone()));

    let remapped = remap_ids(&original, &mapping);

    assert_eq!(
        remapped["nodes"][fresh(&mapping, CONNECTOR)],
        connector(&fresh(&mapping, FIGURE), &fresh(&mapping, FACTS))
    );
    parse(remapped);
}

#[test]
fn drafts_equal_to_the_published_state_end_up_equal_to_the_head() {
    let source = with_element(
        with_connector(connector(FIGURE, HISTORY_TEXT)),
        OTHER_CONNECTOR,
        connector(HISTORY_HEADING, FACTS),
    );
    for target in [HISTORY, HISTORY_TEXT, FIGURE, HISTORY_HEADING, CONNECTOR] {
        let setup = Setup::redacting(source.clone(), &[target]);
        for step in [DraftStep::ElementWise, DraftStep::Redaction] {
            let rewrite = setup.rewrite(&source, step);

            assert_eq!(rewrite.step, step, "{target}");
            assert_eq!(rewrite.document, setup.head, "{target}");
        }
    }
}

#[test]
fn drafts_lose_new_connectors_to_removed_nodes() {
    let setup = Setup::redacting(article_with_wide_layout(), &[HISTORY]);
    let draft = with_element(
        with_connector(connector(FIGURE, HISTORY_TEXT)),
        OTHER_CONNECTOR,
        connector(FIGURE, FACTS),
    );

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    let json = serialized(&rewrite);
    assert!(!json.contains(CONNECTOR));
    assert!(json.contains(OTHER_CONNECTOR));
}

#[test]
fn drafts_take_the_description_of_a_kept_head() {
    let published = with_connector(connector(HISTORY_TEXT, FACTS));
    let mut clean = published.clone();
    clean["nodes"][CONNECTOR]["alt"] = json!("clean relation");
    let mut unconnected = clean.clone();
    unconnected["nodes"][CONNECTOR]["to"]["node"] = json!(FIGURE);
    for target in [HISTORY_TEXT, HISTORY_PARAGRAPH] {
        let setup = Setup::remapping(clean.clone(), &[target]);
        let rewrite = setup.rewrite(&published, DraftStep::ElementWise);
        assert_eq!(rewrite.step, DraftStep::ElementWise);
        assert_eq!(rewrite.document, setup.head, "{target}");

        let setup = Setup::remapping(unconnected.clone(), &[target]);
        let rewrite = setup.rewrite(&published, DraftStep::ElementWise);
        let json = serialized(&rewrite);
        assert_eq!(rewrite.step, DraftStep::ElementWise);
        assert!(json.contains(CONNECTOR));
        assert!(!json.contains("relation"), "{target}");
    }
}

#[test]
fn drafts_with_own_text_beside_removed_text_take_the_description_of_the_head() {
    let published = with_connector(connector(HISTORY_TEXT, FACTS));
    let mut clean = published.clone();
    clean["nodes"][CONNECTOR]["alt"] = json!("clean relation");
    let mut draft = published.clone();
    draft["nodes"][HISTORY_TEXT]["blocks"]
        .as_array_mut()
        .unwrap()
        .push(paragraph_node(CELL, text_of("own text"))["blocks"][0].clone());

    for (setup, expected) in [
        (Setup::redacting(published, &[HISTORY_PARAGRAPH]), None),
        (
            Setup::remapping(clean, &[HISTORY_PARAGRAPH]),
            Some("clean relation"),
        ),
        (
            Setup::remapping(article_with_wide_layout(), &[HISTORY_PARAGRAPH]),
            None,
        ),
    ] {
        for step in [DraftStep::ElementWise, DraftStep::Redaction] {
            let rewrite = setup.rewrite(&draft, step);

            assert_eq!(rewrite.step, step);
            let value = serde_json::to_value(&rewrite.document).unwrap();
            assert!(value.to_string().contains("own text"));
            assert_eq!(value["nodes"][CONNECTOR]["type"], "connector");
            assert_eq!(
                value["nodes"][CONNECTOR].get("alt").and_then(Value::as_str),
                expected
            );
        }
    }
}

#[test]
fn plans_list_connectors_attached_to_retired_content() {
    let source = with_element(
        with_connector(connector(HISTORY_TEXT, FACTS)),
        OTHER_CONNECTOR,
        connector(FIGURE, SHAPE),
    );

    let paragraph = redacted(source.clone(), &[HISTORY_PARAGRAPH]);
    assert_eq!(paragraph.plan.attached_connectors, ids(&[CONNECTOR]));

    let removed = redacted(source, &[HISTORY]);
    assert!(removed.plan.attached_connectors.is_empty());
    assert!(removed.plan.retired.contains(&id_of(CONNECTOR)));
}

#[test]
fn drafts_lose_descriptions_of_removed_text_they_deleted_or_moved() {
    let published = with_connector(connector(HISTORY_TEXT, FACTS));
    let setup = Setup::redacting(published.clone(), &[HISTORY_PARAGRAPH]);
    let own_block = paragraph_node(CELL, text_of("own text"))["blocks"][0].clone();
    let mut deleted = published.clone();
    deleted["nodes"][HISTORY_TEXT]["blocks"] = json!([own_block]);
    let mut moved = deleted.clone();
    moved["nodes"][INTRO]["blocks"]
        .as_array_mut()
        .unwrap()
        .push(published["nodes"][HISTORY_TEXT]["blocks"][0].clone());

    for draft in [deleted, moved] {
        for step in [DraftStep::ElementWise, DraftStep::Redaction] {
            let rewrite = setup.rewrite(&draft, step);

            assert_eq!(rewrite.step, step);
            let value = serde_json::to_value(&rewrite.document).unwrap();
            assert!(value.to_string().contains("own text"));
            assert_eq!(value["nodes"][CONNECTOR]["type"], "connector");
            assert!(!value.to_string().contains(SECRET));
        }
    }
}

#[test]
fn drafts_keep_descriptions_the_redaction_did_not_touch() {
    let published = with_connector(connector(FIGURE, FACTS));
    let setup = Setup::redacting(published.clone(), &[HISTORY_PARAGRAPH]);

    let rewrite = setup.rewrite(&published, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    assert_eq!(rewrite.document, setup.head);
    assert!(serialized(&rewrite).contains(SECRET));
}

#[test]
fn drafts_lose_descriptions_of_new_connectors_to_content_the_head_redacted() {
    let published = with_element(
        with_connector(connector(HISTORY_TEXT, FACTS)),
        OTHER_CONNECTOR,
        connector(FIGURE, SHAPE),
    );
    let setup = Setup::redacting(published.clone(), &[HISTORY_PARAGRAPH]);
    let mut duplicated = published.clone();
    duplicated["nodes"][HISTORY_TEXT]["blocks"] =
        json!([paragraph_node(CELL, text_of("own text"))["blocks"][0].clone()]);
    duplicated["nodes"][COPIED_CONNECTOR] = connector(FACTS, HISTORY_TEXT);
    duplicated["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(COPIED_CONNECTOR));
    let mut copied = duplicated.clone();
    copied["nodes"].as_object_mut().unwrap().remove(CONNECTOR);
    copied["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .retain(|child| child != CONNECTOR);

    for draft in [duplicated, copied] {
        for step in [DraftStep::ElementWise, DraftStep::Redaction] {
            let rewrite = setup.rewrite(&draft, step);

            assert_eq!(rewrite.step, step);
            let value = serde_json::to_value(&rewrite.document).unwrap();
            assert!(value.to_string().contains("own text"));
            assert_eq!(value["nodes"][COPIED_CONNECTOR]["type"], "connector");
            assert_eq!(value["nodes"][COPIED_CONNECTOR].get("alt"), None);
            assert_eq!(value["nodes"][OTHER_CONNECTOR]["alt"], SECRET);
        }
    }
}

#[test]
fn drafts_keep_the_description_of_reattached_connectors_only_while_it_equals_the_head() {
    let mut clean = with_connector(connector(HISTORY_TEXT, FACTS));
    clean["nodes"][CONNECTOR]["alt"] = json!("clean relation");
    let setup = Setup::remapping(clean.clone(), &[HISTORY_PARAGRAPH]);
    let mut reattached = clean;
    reattached["nodes"][CONNECTOR]["from"]["node"] = json!(FIGURE);
    reattached["nodes"][CONNECTOR]["to"]["node"] = json!(SHAPE);
    let mut described = reattached.clone();
    described["nodes"][CONNECTOR]["alt"] = json!(SECRET);

    for (draft, expected) in [(reattached, Some("clean relation")), (described, None)] {
        let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

        assert_eq!(rewrite.step, DraftStep::ElementWise);
        let value = serde_json::to_value(&rewrite.document).unwrap();
        assert_eq!(value["nodes"][CONNECTOR]["from"]["node"], FIGURE);
        assert_eq!(
            value["nodes"][CONNECTOR].get("alt").and_then(Value::as_str),
            expected
        );
    }
}

fn without_connector(mut document: Value, id: &str) -> Value {
    document["nodes"].as_object_mut().unwrap().remove(id);
    document["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .retain(|child| child != id);
    document
}

#[test]
fn drafts_lose_descriptions_of_text_removed_only_from_an_earlier_revision() {
    let removed = with_element(
        with_connector(connector(HISTORY_TEXT, FACTS)),
        OTHER_CONNECTOR,
        connector(FIGURE, SHAPE),
    );
    let mut edited = removed.clone();
    edited["nodes"][HISTORY_TEXT]["blocks"][0]["content"] = text_of("edited text");
    let mut reattached = edited.clone();
    reattached["nodes"][CONNECTOR]["from"]["node"] = json!(FIGURE);
    reattached["nodes"][CONNECTOR]["alt"] = json!("clean relation");
    let mut kept = removed.clone();
    kept["nodes"][HISTORY_TEXT]["blocks"] =
        json!([paragraph_node(CELL, text_of("own text"))["blocks"][0].clone()]);
    let mut moved = kept.clone();
    moved["nodes"][INTRO]["blocks"]
        .as_array_mut()
        .unwrap()
        .push(removed["nodes"][HISTORY_TEXT]["blocks"][0].clone());
    let mut rewired = kept.clone();
    rewired["nodes"][CONNECTOR]["from"]["node"] = json!(SHAPE);
    let mut copied = without_connector(kept.clone(), CONNECTOR);
    copied = with_element(copied, COPIED_CONNECTOR, connector(FACTS, HISTORY_TEXT));

    for head in [without_connector(edited, CONNECTOR), reattached] {
        let setup = Setup::beside(&removed, &head, &[HISTORY_PARAGRAPH]);
        for (draft, connector) in [
            (&kept, CONNECTOR),
            (&moved, CONNECTOR),
            (&rewired, CONNECTOR),
            (&copied, COPIED_CONNECTOR),
        ] {
            for step in [DraftStep::ElementWise, DraftStep::Redaction] {
                let rewrite = setup.rewrite(draft, step);

                let value = serde_json::to_value(&rewrite.document).unwrap();
                assert!(value.to_string().contains("own text"), "{connector}");
                assert_eq!(value["nodes"][connector]["type"], "connector");
                assert_eq!(value["nodes"][connector].get("alt"), None, "{connector}");
                assert_eq!(value["nodes"][OTHER_CONNECTOR]["alt"], SECRET);
            }
        }
    }
}

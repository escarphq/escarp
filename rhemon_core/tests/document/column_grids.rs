// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    ComparisonLimits, DraftStep, ErrorCode, IdMapping, RedactionPlan, RedactionTargets,
    compare_documents, remap_ids,
};
use serde_json::{Value, json};

use crate::{
    fixtures::*,
    redaction::{redacted, redaction_of},
    redaction_drafts::Setup,
};

const GRID_SECRET: &str = "grid note about J. Doe";

const GROUP: &str = "00000000-0000-7000-8000-000000000c00";

fn with_grid(grid: Value) -> Value {
    let mut document = article_with_wide_layout();
    document["nodes"][ARTICLE]["layouts"]["wide"]["columnGrid"] = grid;
    document
}

fn with_group_layout(layout: Value) -> Value {
    with_element(
        article_with_wide_layout(),
        GROUP,
        json!({
            "type": "group",
            "children": [],
            "layouts": { "wide": layout },
            "frames": { "wide": { "x": 0, "y": 900, "width": 300, "height": 200, "z": 9 } }
        }),
    )
}

#[test]
fn round_trips_column_grids_in_canonical_form() {
    let full = with_grid(json!({ "count": 12, "gutter": 24, "margin": 64 }));
    let group = with_group_layout(json!({
        "mode": "free",
        "width": 300,
        "height": 200,
        "columnGrid": { "count": 4, "gutter": 8 }
    }));

    assert_eq!(round_trip(full.clone()), full);
    assert_eq!(round_trip(group.clone()), group);
}

#[test]
fn omits_empty_gutters_and_margins() {
    let explicit = with_grid(json!({ "count": 6, "gutter": 0, "margin": 0 }));

    assert_eq!(round_trip(explicit), with_grid(json!({ "count": 6 })));
}

#[test]
fn accepts_the_limits_of_column_grids() {
    parse(with_grid(json!({ "count": 1 })));
    parse(with_grid(
        json!({ "count": 24, "gutter": 1000, "margin": 1000 }),
    ));
}

#[test]
fn rejects_invalid_column_grids() {
    for grid in [
        json!(12),
        json!({}),
        json!({ "count": 0 }),
        json!({ "count": 25 }),
        json!({ "count": 2.5 }),
        json!({ "count": 12, "gutter": -1 }),
        json!({ "count": 12, "gutter": 1001 }),
        json!({ "count": 12, "margin": 1.5 }),
        json!({ "count": 12, "margin": "wide" }),
    ] {
        assert_rejected(with_grid(grid), ErrorCode::InvalidLayout);
    }
}

#[test]
fn only_free_layouts_hold_column_grids() {
    let auto = with_group_layout(json!({
        "mode": "auto",
        "direction": "row",
        "gap": 0,
        "padding": 0,
        "align": "start",
        "columnGrid": { "count": 2 }
    }));
    let unknown = with_group_layout(json!({ "mode": "masonry", "columnGrid": { "count": 2 } }));

    assert_rejected(auto, ErrorCode::InvalidLayout);
    assert_eq!(round_trip(unknown.clone()), unknown);
}

#[test]
fn unknown_grid_fields_are_accepted_only_from_the_base() {
    let base = with_grid(json!({ "count": 12 }));

    assert_unknown_content_needs_base(with_grid(json!({ "count": 12, "rows": 8 })), base);
}

#[test]
fn grid_changes_are_presentation_changes_of_their_container() {
    let from = with_grid(json!({ "count": 12 }));
    let to = with_grid(json!({ "count": 8, "gutter": 16 }));

    let comparison = compare_documents(
        Some(&parse(from)),
        &parse(to),
        ComparisonLimits {
            changes: usize::MAX,
            bytes: usize::MAX,
        },
    );

    let changes: Vec<String> = comparison
        .changes
        .iter()
        .map(|change| change.id.to_string())
        .collect();
    assert_eq!(changes, [format!("node:{ARTICLE}:presentation")]);
}

#[test]
fn grids_do_not_change_canvas_heights_and_survive_redactions() {
    let grid = json!({ "count": 12, "gutter": 24 });
    let source = with_grid(grid.clone());

    let outcome = redacted(source.clone(), &[HISTORY_PARAGRAPH]);

    assert_eq!(
        parse(source).canvas_heights(),
        parse(article_with_wide_layout()).canvas_heights()
    );
    assert_eq!(
        outcome.value["nodes"][ARTICLE]["layouts"]["wide"]["columnGrid"],
        grid
    );
}

#[test]
fn removing_everything_drops_unknown_grid_fields_of_the_root() {
    let source = with_grid(json!({ "count": 12, "note": GRID_SECRET }));

    let outcome = redaction_of(source.clone(), &RedactionTargets::Everything).unwrap();

    assert!(parse(source).holds_root_style());
    assert!(outcome.plan.removes_root_style);
    assert!(outcome.document.is_fully_removed());
    assert!(!outcome.value.to_string().contains(GRID_SECRET));
    assert_eq!(
        outcome.value["nodes"][ARTICLE]["layouts"]["wide"]["columnGrid"],
        json!({ "count": 12 })
    );
}

#[test]
fn drafts_keep_only_unknown_grid_fields_shared_with_the_head() {
    let removed = with_grid(json!({ "count": 12, "note": GRID_SECRET, "shared": 1 }));
    let plan = RedactionPlan::new(&parse(removed.clone()), &RedactionTargets::Everything).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());
    let published = with_grid(json!({ "count": 12, "note": "published note", "shared": 1 }));
    let head = parse(remap_ids(&published, &mapping));
    let setup = Setup {
        retires_root_style: true,
        ..Setup::of_plan(plan, mapping, head)
    };

    for step in [DraftStep::ElementWise, DraftStep::Redaction] {
        let rewrite = setup.rewrite(&removed, step);
        let value = serde_json::to_value(&rewrite.document).unwrap();

        assert!(!value.to_string().contains(GRID_SECRET), "{step:?}");
        assert_eq!(
            value["nodes"][ARTICLE]["layouts"]["wide"]["columnGrid"],
            json!({ "count": 12, "shared": 1 }),
            "{step:?}"
        );
    }
}

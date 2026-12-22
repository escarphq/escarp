// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    DraftStep, ErrorCode, PassageRole, RedactionTargets,
    limits::{MAX_CONTENT_ITEMS, MAX_TABLE_ROWS},
    remap_ids,
};
use serde_json::{Value, json};

use crate::{
    fixtures::*,
    redaction::{assert_secret_gone, ids, redacted, redaction_of},
    redaction_drafts::{Setup, serialized},
    remap::{fresh, id_of, mapping_of},
};

const TABLE: &str = "00000000-0000-7000-8000-000000000b00";
const HEADER: &str = "00000000-0000-7000-8000-000000000b01";
const SIDE: &str = "00000000-0000-7000-8000-000000000b02";
const LEFT: &str = "00000000-0000-7000-8000-000000000b03";
const RIGHT: &str = "00000000-0000-7000-8000-000000000b04";
const CELL_CITATION: &str = "00000000-0000-7000-8000-000000000b05";
const CAPTION_CITATION: &str = "00000000-0000-7000-8000-000000000b06";
const SECRET: &str = "secret cell";

fn table() -> Value {
    json!({
        "type": "table",
        "caption": [
            { "type": "text", "text": "Members" },
            { "type": "citation", "id": CAPTION_CITATION, "sources": [PAPER] }
        ],
        "columns": [{ "width": 2 }, {}, { "width": 1.5 }],
        "rows": [
            { "cells": [
                { "id": HEADER, "content": text_of("Year"), "colspan": 2, "align": "center" },
                { "id": SIDE, "content": text_of("Side"), "rowspan": 2, "valign": "middle" }
            ] },
            { "cells": [
                { "id": LEFT, "content": text_of("2026"), "fill": "#ffeeaa" },
                {
                    "id": RIGHT,
                    "content": [
                        { "type": "text", "text": SECRET },
                        { "type": "citation", "id": CELL_CITATION, "sources": [BOOK] }
                    ],
                    "align": "end"
                }
            ] }
        ],
        "headerRows": 1,
        "headerColumns": 1,
        "lines": { "show": "rows", "color": "#112233", "width": 0.5 }
    })
}

fn with_table(table: Value) -> Value {
    with_element(article(), TABLE, table)
}

fn changed(change: impl FnOnce(&mut Value)) -> Value {
    let mut table = table();
    change(&mut table);
    with_table(table)
}

fn grid(columns: usize, rows: &[&[(u32, u32)]]) -> Value {
    let mut number = 0xc00;
    let rows: Vec<Value> = rows
        .iter()
        .map(|cells| {
            let cells: Vec<Value> = cells
                .iter()
                .map(|(colspan, rowspan)| {
                    number += 1;
                    json!({
                        "id": id(number), "content": [], "colspan": colspan, "rowspan": rowspan
                    })
                })
                .collect();
            json!({ "cells": cells })
        })
        .collect();
    with_table(json!({
        "type": "table", "columns": vec![json!({}); columns], "rows": rows
    }))
}

#[test]
fn round_trips_tables_in_canonical_form() {
    let document = with_table(table());
    assert_eq!(round_trip(document.clone()), document);

    let defaults = round_trip(changed(|table| {
        table["caption"] = json!([]);
        table["headerRows"] = json!(0);
        table["headerColumns"] = json!(0);
        table["rows"][1]["cells"][0]["colspan"] = json!(1);
        table["rows"][1]["cells"][0]["rowspan"] = json!(1);
    }));
    let node = &defaults["nodes"][TABLE];
    for key in ["caption", "headerRows", "headerColumns"] {
        assert!(node.get(key).is_none(), "{key}");
    }
    assert_eq!(
        node["rows"][1]["cells"][0],
        table()["rows"][1]["cells"][0],
        "spans of one are omitted"
    );
}

#[test]
fn rejects_invalid_table_fields() {
    let changes: [fn(&mut Value); 13] = [
        |table| table["columns"] = json!([]),
        |table| table["rows"] = json!([]),
        |table| table["columns"][0]["width"] = json!(0.5),
        |table| table["headerRows"] = json!(3),
        |table| table["headerColumns"] = json!(4),
        |table| table["headerRows"] = json!(-1),
        |table| table["lines"]["show"] = json!("some"),
        |table| table["lines"]["width"] = json!(0),
        |table| table["lines"]["color"] = json!("red"),
        |table| table["rows"][0]["cells"][0]["align"] = json!("justify"),
        |table| table["rows"][0]["cells"][0]["valign"] = json!("center"),
        |table| table["rows"][0]["cells"][0]["fill"] = json!("url(#a)"),
        |table| table["rows"][0]["cells"][0]["colspan"] = json!(u64::MAX),
    ];
    for change in changes {
        assert_rejected(changed(change), ErrorCode::InvalidTable);
    }
    assert_rejected(
        changed(|table| table["rows"][0]["cells"][0]["id"] = json!(LEFT)),
        ErrorCode::DuplicateId,
    );
    assert_rejected(
        changed(|table| table["children"] = json!([])),
        ErrorCode::InvalidChildren,
    );
}

#[test]
fn accepts_grids_that_are_filled_exactly() {
    parse(grid(2, &[&[(1, 1), (1, 1)], &[(2, 1)]]));
    parse(grid(3, &[&[(1, 2), (2, 1)], &[(1, 1), (1, 1)]]));
    parse(grid(2, &[&[(2, 2)], &[]]));
    parse(grid(
        3,
        &[&[(1, 1), (1, 2), (1, 1)], &[(1, 1), (1, 1)], &[(3, 1)]],
    ));
}

#[test]
fn rejects_grids_with_overlaps_gaps_and_overflows() {
    for document in [
        grid(3, &[&[(1, 1), (1, 2), (1, 1)], &[(2, 1), (1, 1)]]),
        grid(2, &[&[(1, 1)]]),
        grid(2, &[&[(2, 1)], &[]]),
        grid(2, &[&[(1, 1), (2, 1)]]),
        grid(2, &[&[(1, 1), (1, 1), (1, 1)]]),
        grid(2, &[&[(1, 2), (1, 1)], &[(1, 1), (1, 1)]]),
        grid(1, &[&[(1, 1)], &[(1, 2)]]),
    ] {
        assert_rejected(document, ErrorCode::InvalidTable);
    }
}

#[test]
fn limits_the_size_of_tables() {
    let columns = vec![json!({}); 101];
    assert_rejected(
        changed(|table| table["columns"] = json!(columns)),
        ErrorCode::LimitExceeded,
    );
    let rows = |count: u32| {
        let cells: Vec<Value> = (0..count)
            .map(|row| json!({ "cells": [{ "id": id(0x10_000 + row), "content": [] }] }))
            .collect();
        with_table(json!({ "type": "table", "columns": [{}], "rows": cells }))
    };
    parse(rows(MAX_TABLE_ROWS));
    assert_rejected(rows(MAX_TABLE_ROWS + 1), ErrorCode::LimitExceeded);

    let row: &[(u32, u32)] = &[(1, 1); 30];
    assert_rejected(grid(30, &[row; 2_000]), ErrorCode::LimitExceeded);
}

#[test]
fn counts_table_columns_as_content_items() {
    let tables = |count: u32| {
        (0..count).fold(article(), |document, number| {
            let table = json!({
                "type": "table",
                "columns": vec![json!({}); 100],
                "rows": [{ "cells": [
                    { "id": id(0x40_000 + number), "content": [], "colspan": 100 }
                ] }]
            });
            with_element(document, &id(0x30_000 + number), table)
        })
    };
    let largest_count = u32::try_from(MAX_CONTENT_ITEMS / 102).unwrap();

    parse(tables(largest_count - 1));
    assert_rejected(tables(largest_count + 1), ErrorCode::LimitExceeded);
}

#[test]
fn accepts_unknown_table_fields_only_from_the_base() {
    let changes: [fn(&mut Value); 5] = [
        |table| table["zebra"] = json!(true),
        |table| table["columns"][0]["align"] = json!("end"),
        |table| table["rows"][0]["height"] = json!(40),
        |table| table["rows"][0]["cells"][0]["scope"] = json!("col"),
        |table| table["lines"]["cap"] = json!("round"),
    ];
    for change in changes {
        assert_unknown_content_needs_base(changed(change), with_table(table()));
    }
}

#[test]
fn reads_the_caption_before_the_cells() {
    let document = parse(with_table(table()));

    let passages: Vec<(PassageRole, String)> = document
        .text_passages()
        .into_iter()
        .skip(8)
        .map(|passage| (passage.role, passage.text))
        .collect();

    assert_eq!(
        passages,
        ["Members", "Year", "Side", "2026", SECRET]
            .map(|text| (PassageRole::Body, text.to_owned()))
    );
}

#[test]
fn redacted_cells_keep_only_their_spans() {
    let mut source = with_table(table());
    source["nodes"][TABLE]["rows"][0]["cells"][1]["fill"] = json!("#ff0000");
    source["nodes"][TABLE]["rows"][0]["cells"][1]["note"] = json!("unknown");

    let outcome = redacted(source.clone(), &[SIDE, RIGHT]);

    let rows = &outcome.node(TABLE)["rows"];
    assert_eq!(
        rows[0]["cells"][1],
        json!({
            "id": outcome.fresh(SIDE), "content": [{ "type": "redaction" }], "rowspan": 2
        })
    );
    assert_eq!(
        rows[1]["cells"][1],
        json!({ "id": outcome.fresh(RIGHT), "content": [{ "type": "redaction" }] })
    );
    assert_eq!(rows[1]["cells"][0], table()["rows"][1]["cells"][0]);
    assert_secret_gone(&outcome, SECRET);
    assert_eq!(outcome.plan.retired, ids(&[SIDE, RIGHT, CELL_CITATION]));
    assert_eq!(
        outcome.document.marker_owners(),
        BTreeSet::from([id_of(&outcome.fresh(SIDE)), id_of(&outcome.fresh(RIGHT))])
    );
    let removed = outcome.document.removed_ids();
    assert!(removed.contains(&id_of(&outcome.fresh(SIDE))));
    assert!(!removed.contains(&id_of(TABLE)));
}

#[test]
fn redacting_the_table_retires_its_cells_and_citations() {
    let outcome = redacted(with_table(table()), &[TABLE]);

    assert_eq!(outcome.node(TABLE), &json!({ "type": "redacted" }));
    assert_eq!(
        outcome.plan.retired,
        ids(&[
            TABLE,
            HEADER,
            SIDE,
            LEFT,
            RIGHT,
            CELL_CITATION,
            CAPTION_CITATION
        ])
    );
}

#[test]
fn citations_in_captions_and_cells_are_replaced_in_place() {
    let outcome = redacted(with_table(table()), &[CELL_CITATION, CAPTION_CITATION]);

    let node = outcome.node(TABLE);
    assert_eq!(node["caption"][1], json!({ "type": "redaction" }));
    assert_eq!(
        node["rows"][1]["cells"][1]["content"][1],
        json!({ "type": "redaction" })
    );
    assert_eq!(node["rows"][1]["cells"][1]["align"], "end");
}

#[test]
fn tables_are_removed_with_whole_revisions() {
    let outcome = redaction_of(with_table(table()), &RedactionTargets::Everything).unwrap();

    assert!(outcome.document.is_fully_removed());
    assert_secret_gone(&outcome, SECRET);
}

#[test]
fn remap_rewrites_cells_and_their_citations() {
    let original = with_table(table());
    let document = parse(original.clone());
    let mapping = mapping_of(&document);

    let remapped = remap_ids(&original, &mapping);

    let node = &remapped["nodes"][fresh(&mapping, TABLE)];
    let cell = &node["rows"][1]["cells"][1];
    assert_eq!(cell["id"], fresh(&mapping, RIGHT));
    assert_eq!(cell["content"][1]["id"], fresh(&mapping, CELL_CITATION));
    assert_eq!(
        node["caption"][1]["sources"],
        json!([fresh(&mapping, PAPER)])
    );
    assert!(
        parse(remapped)
            .positional_ids()
            .is_disjoint(&document.positional_ids())
    );
}

#[test]
fn retired_cells_in_drafts_take_the_state_of_the_head() {
    let setup = Setup::redacting(with_table(table()), &[LEFT]);
    let mut draft = with_table(table());
    let rows = &mut draft["nodes"][TABLE]["rows"];
    rows[1]["cells"][0]["content"] = text_of("secret in the draft");
    rows[1]["cells"][1]["content"] = text_of("own edit");

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    assert!(rewrite.marker_owners.contains(&setup.fresh(LEFT)));
    let json = serialized(&rewrite);
    assert!(!json.contains("secret in the draft"));
    assert!(!json.contains("#ffeeaa"));
    assert!(json.contains("own edit"));
}

#[test]
fn unknown_fields_of_rows_columns_and_lines_leave_with_their_table() {
    let mut source = with_table(table());
    let node = &mut source["nodes"][TABLE];
    node["rows"][0]["note"] = json!(SECRET);
    node["columns"][1]["note"] = json!(SECRET);
    node["lines"]["note"] = json!(SECRET);
    node["rows"][1]["cells"][0]["note"] = json!(SECRET);

    let outcome = redacted(source.clone(), &[TABLE]);
    assert_eq!(outcome.node(TABLE), &json!({ "type": "redacted" }));
    assert_secret_gone(&outcome, SECRET);

    let cell = redacted(source.clone(), &[LEFT]);
    assert_eq!(
        cell.node(TABLE)["rows"][1]["cells"][0],
        json!({ "id": cell.fresh(LEFT), "content": [{ "type": "redaction" }] })
    );

    let setup = Setup::remapping(with_table(table()), &[TABLE]);
    let rewrite = setup.rewrite(&source, DraftStep::ElementWise);
    assert_eq!(rewrite.step, DraftStep::ElementWise);
    assert_eq!(rewrite.document, setup.head);
}

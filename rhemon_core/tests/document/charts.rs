// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{Document, ErrorCode, PassageRole};
use serde_json::{Value, json};

use crate::{
    fixtures::*,
    redaction::{assert_secret_gone, ids, redacted},
};

const CHART: &str = "00000000-0000-7000-8000-000000000d00";
const CHART_CITATION: &str = "00000000-0000-7000-8000-000000000d01";

fn chart() -> Value {
    json!({
        "type": "chart",
        "chart": "bar",
        "title": "Members per year",
        "description": "The number of members doubles.",
        "categories": ["2025", "2026", ""],
        "series": [
            { "name": "Active", "color": "#336699", "values": [10, 20.5, null] },
            { "name": "Passive", "values": [-1, 0, 4] }
        ],
        "unit": "people",
        "xAxis": { "title": "Year" },
        "yAxis": { "title": "Members", "min": -10, "max": 30.5 },
        "horizontal": true,
        "stacked": true,
        "values": true,
        "legend": "top",
        "caption": [
            { "type": "text", "text": "Own count" },
            { "type": "citation", "id": CHART_CITATION, "sources": [PAPER], "locator": "p. 3" }
        ]
    })
}

fn pie() -> Value {
    json!({
        "type": "chart", "chart": "pie", "title": "Shares", "categories": ["A", "B"],
        "series": [{ "name": "", "values": [1, 3] }]
    })
}

fn with_chart(chart: Value) -> Value {
    with_element(article(), CHART, chart)
}

fn changed(mut chart: Value, change: impl FnOnce(&mut Value)) -> Value {
    change(&mut chart);
    with_chart(chart)
}

fn to_canonical(document: &str) -> String {
    serde_json::to_string(&Document::from_slice(document.as_bytes()).unwrap()).unwrap()
}

#[test]
fn round_trips_charts_in_canonical_form() {
    for document in [with_chart(chart()), with_chart(pie())] {
        assert_eq!(round_trip(document.clone()), document);
    }

    let defaults = round_trip(changed(pie(), |chart| {
        chart["chart"] = json!("line");
        chart["description"] = json!("");
        chart["unit"] = json!("");
        chart["xAxis"] = json!({ "title": "" });
        chart["yAxis"] = json!({});
        chart["horizontal"] = json!(false);
        chart["stacked"] = json!(false);
        chart["values"] = json!(false);
        chart["caption"] = json!([]);
        chart["series"][0]["values"] = json!([1.0, 3.0]);
    }));
    let mut expected = pie();
    expected["chart"] = json!("line");
    assert_eq!(defaults["nodes"][CHART], expected);
}

#[test]
fn keeps_very_small_and_very_large_values_exactly() {
    for value in [
        "7.2662597461601064e-9",
        "1.2345678901234567e-30",
        "-3.1234567890123454e-7",
        "123456789012345.67",
        "-999999999999999.9",
        "1000000000000000",
    ] {
        let source = changed(pie(), |chart| {
            chart["chart"] = json!("bar");
            chart["series"][0]["values"][0] = json!(0.125);
        })
        .to_string()
        .replace("0.125", value);

        let first = to_canonical(&source);
        assert!(first.contains(&format!("[{value},3]")), "{first}");
        assert_eq!(to_canonical(&first), first);
    }
}

#[test]
fn rejects_invalid_charts() {
    let changes: [fn(&mut Value); 15] = [
        |chart| chart["chart"] = json!("radar"),
        |chart| chart["title"] = json!(null),
        |chart| chart["title"] = json!("line\nbreak"),
        |chart| chart["categories"] = json!([1, 2, 3]),
        |chart| chart["categories"] = json!(["2025"]),
        |chart| chart["series"][0]["values"] = json!([1, 2, "3"]),
        |chart| chart["series"][0]["values"] = json!([1, 2, 1.1e15]),
        |chart| chart["series"][0]["color"] = json!("red"),
        |chart| chart["yAxis"]["min"] = json!(30.5),
        |chart| chart["yAxis"]["max"] = json!(1e300),
        |chart| chart["legend"] = json!("left"),
        |chart| chart["values"] = json!("yes"),
        |chart| chart["chart"] = json!("line"),
        |chart| {
            chart["chart"] = json!("line");
            chart["horizontal"] = json!(false);
        },
        |chart| chart["chart"] = json!("area"),
    ];
    for change in changes {
        assert_rejected(changed(chart(), change), ErrorCode::InvalidChart);
    }
    assert_rejected(
        changed(pie(), |chart| chart["xAxis"] = json!({ "title": "Year" })),
        ErrorCode::InvalidChart,
    );
}

#[test]
fn limits_the_size_of_charts() {
    let changes: [fn(&mut Value); 6] = [
        |chart| chart["title"] = json!("x".repeat(301)),
        |chart| chart["description"] = json!("x".repeat(2_001)),
        |chart| chart["unit"] = json!("x".repeat(41)),
        |chart| chart["categories"] = json!(vec!["x"; 501]),
        |chart| chart["categories"][0] = json!("x".repeat(201)),
        |chart| {
            chart["series"] = json!(vec![json!({ "name": "x", "values": [1, 2, 3] }); 21]);
        },
    ];
    for change in changes {
        assert_rejected(changed(chart(), change), ErrorCode::LimitExceeded);
    }

    let large = json!({
        "type": "chart", "chart": "line", "title": "Large", "categories": vec![""; 500],
        "series": vec![json!({ "name": "x", "values": vec![1; 500] }); 20]
    });
    let four = (0..4).fold(article(), |document, number| {
        with_element(document, &id(0xd10 + number), large.clone())
    });
    parse(four.clone());
    assert_rejected(with_element(four, CHART, large), ErrorCode::LimitExceeded);
}

#[test]
fn defers_missing_chart_data_in_drafts() {
    let changes: [fn(&mut Value); 4] = [
        |chart| chart["title"] = json!(" "),
        |chart| {
            chart["categories"] = json!([]);
            chart["series"] = json!([]);
        },
        |chart| {
            chart["series"] = json!([{ "name": "Empty", "values": [null, null, null] }]);
        },
        |chart| chart["series"][1]["name"] = json!(" "),
    ];
    for change in changes {
        assert_deferred(changed(chart(), change), ErrorCode::InvalidChart, CHART);
    }
    let pie_changes: [fn(&mut Value); 3] = [
        |chart| {
            chart["series"] = json!([
                { "name": "A", "values": [1, 2] }, { "name": "B", "values": [1, 2] }
            ]);
        },
        |chart| chart["series"][0]["values"] = json!([5, -1]),
        |chart| chart["series"][0]["values"] = json!([0, null]),
    ];
    for change in pie_changes {
        assert_deferred(changed(pie(), change), ErrorCode::InvalidChart, CHART);
    }
}

#[test]
fn accepts_unknown_chart_fields_only_from_the_base() {
    let changes: [fn(&mut Value); 4] = [
        |chart| chart["smooth"] = json!(true),
        |chart| chart["series"][0]["marker"] = json!("dot"),
        |chart| chart["xAxis"]["min"] = json!(1),
        |chart| chart["yAxis"]["scale"] = json!("log"),
    ];
    for change in changes {
        assert_unknown_content_needs_base(changed(chart(), change), with_chart(chart()));
    }

    let mut base = chart();
    base["xAxis"]["scale"] = json!("log");
    let moved = changed(chart(), |chart| chart["yAxis"]["scale"] = json!("log"));
    assert_unknown_content_needs_base(moved, with_chart(base));
}

#[test]
fn reads_chart_labels_but_no_numbers() {
    let passages: Vec<(PassageRole, String)> = parse(with_chart(chart()))
        .text_passages()
        .into_iter()
        .skip(8)
        .map(|passage| (passage.role, passage.text))
        .collect();

    assert_eq!(
        passages,
        [
            (PassageRole::Body, "Members per year"),
            (
                PassageRole::AlternativeText,
                "The number of members doubles."
            ),
            (PassageRole::Body, "2025, 2026"),
            (PassageRole::Body, "Active, Passive"),
            (PassageRole::Body, "Own count"),
        ]
        .map(|(role, text)| (role, text.to_owned()))
    );
}

#[test]
fn charts_are_redacted_as_a_whole_or_by_their_citations() {
    let whole = redacted(with_chart(chart()), &[CHART]);
    assert_eq!(whole.node(CHART), &json!({ "type": "redacted" }));
    assert_eq!(whole.plan.retired, ids(&[CHART, CHART_CITATION]));
    assert_secret_gone(&whole, "Members per year");

    let citation = redacted(with_chart(chart()), &[CHART_CITATION]);
    let mut expected = chart();
    expected["caption"][1] = json!({ "type": "redaction" });
    assert_eq!(citation.node(CHART), &expected);

    let source = redacted(with_chart(chart()), &[PAPER]);
    assert!(source.node(CHART)["caption"][1].get("locator").is_none());
}

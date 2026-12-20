// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    Breakpoint, CanvasKey, Document, DocumentKind, ErrorCode, ValidationLevel,
};
use serde_json::{Value, json};

use crate::fixtures::*;

const GROUP: u32 = 200;
const ARTICLE_LIMIT: u32 = 50_000;
const PROFILE_LIMIT: u32 = 20_000;

fn shape(frames: Value) -> Value {
    json!({ "type": "shape", "shape": "rectangle", "fill": "#112233", "frames": frames })
}

fn frame(y: u32, height: u32) -> Value {
    json!({ "x": 10, "y": y, "width": 100, "height": height, "z": 0 })
}

fn layout(height: u32) -> Value {
    json!({ "mode": "free", "width": 1000, "height": height })
}

fn title(frames: Value) -> Value {
    let mut title = heading("Rhemon");
    title["frames"] = frames;
    title
}

fn canvas(layouts: Value, title_frames: Value, shape_frames: Value) -> Value {
    json!({
        "schema": 1,
        "root": ARTICLE,
        "nodes": {
            ARTICLE: { "type": "article", "children": [TITLE, SHAPE], "layouts": layouts },
            TITLE: title(title_frames),
            SHAPE: shape(shape_frames)
        },
        "sources": {}
    })
}

fn wide_canvas(layout: Value, shape_frame: Value) -> Value {
    canvas(
        json!({ "wide": layout }),
        json!({ "wide": frame(0, 40) }),
        json!({ "wide": shape_frame }),
    )
}

fn measure(value: Value, container: &str, breakpoint: Breakpoint) -> Option<u64> {
    let key = CanvasKey {
        container: container.parse().unwrap(),
        breakpoint,
    };
    parse(value).canvas_heights().get(&key).copied()
}

fn measure_wide(layout: Value, shape_frame: Value) -> u64 {
    measure(wide_canvas(layout, shape_frame), ARTICLE, Breakpoint::Wide).unwrap()
}

fn parse_profile(mut value: Value) -> Document {
    value["nodes"][ARTICLE]["type"] = json!("profile");
    Document::from_value_with(value, DocumentKind::Profile, ValidationLevel::Publication)
        .unwrap()
        .document
}

fn rejected_container(document: &Document, base: Option<&Document>) -> Option<String> {
    let error = document.check_canvas_heights(base).err()?;
    assert_eq!(error.code(), ErrorCode::CanvasTooTall);
    Some(error.location().unwrap().to_string())
}

#[test]
fn canvases_grow_with_their_elements_but_keep_their_own_height() {
    assert_eq!(measure_wide(layout(800), frame(100, 200)), 800);
    assert_eq!(measure_wide(layout(800), frame(700, 250)), 950);
}

#[test]
fn rotated_elements_count_with_their_outer_dimensions() {
    let mut turned = frame(700, 20);
    turned["rotation"] = json!(90);
    assert_eq!(measure_wide(layout(100), turned), 760);

    let mut lowered = json!({ "x": 10, "y": 700, "width": 20, "height": 100, "z": 0 });
    lowered["rotation"] = json!(90);
    assert_eq!(measure_wide(layout(100), lowered), 760);
}

#[test]
fn bottom_padding_follows_every_element_that_does_not_span_the_canvas() {
    let mut padded = layout(100);
    padded["paddingBottom"] = json!(60);
    assert_eq!(measure_wide(padded.clone(), frame(700, 200)), 960);
    assert_eq!(
        measure_wide(
            padded,
            json!({ "x": -5, "y": 700, "width": 1005, "height": 200, "z": 0 })
        ),
        900
    );
}

#[test]
fn bottom_padding_is_canonical_and_belongs_to_the_document_root() {
    let mut padded = layout(100);
    padded["paddingBottom"] = json!(0);
    let serialized = round_trip(wide_canvas(padded.clone(), frame(0, 10)));
    assert_eq!(serialized["nodes"][ARTICLE]["layouts"]["wide"], layout(100));

    for invalid in [json!(-1), json!(1001), json!(1.5), json!("60")] {
        padded["paddingBottom"] = invalid;
        assert_eq!(
            rejection(wide_canvas(padded.clone(), frame(0, 10))),
            ErrorCode::InvalidLayout
        );
    }
}

#[test]
fn every_breakpoint_is_measured_with_the_layout_it_renders() {
    let document = canvas(
        json!({ "compact": layout(300), "wide": layout(500) }),
        json!({ "compact": frame(0, 40), "wide": frame(0, 40) }),
        json!({ "compact": frame(900, 100), "wide": frame(600, 100) }),
    );

    assert_eq!(
        measure(document.clone(), ARTICLE, Breakpoint::Compact),
        Some(1000)
    );
    assert_eq!(
        measure(document.clone(), ARTICLE, Breakpoint::Medium),
        Some(700)
    );
    assert_eq!(measure(document, ARTICLE, Breakpoint::Wide), Some(700));
}

#[test]
fn groups_outside_a_canvas_are_measured_like_the_document() {
    let document = json!({
        "schema": 1,
        "root": ARTICLE,
        "nodes": {
            ARTICLE: { "type": "article", "children": [TITLE, id(GROUP)] },
            TITLE: heading("Rhemon"),
            id(GROUP): {
                "type": "group",
                "children": [SHAPE],
                "layouts": { "wide": { "mode": "free", "width": 10, "height": 10 } }
            },
            SHAPE: shape(json!({ "wide": frame(0, 400) }))
        },
        "sources": {}
    });

    assert_eq!(measure(document.clone(), ARTICLE, Breakpoint::Wide), None);
    assert_eq!(
        measure(document.clone(), &id(GROUP), Breakpoint::Wide),
        Some(400)
    );
    assert_eq!(rejected_container(&parse(document), None), Some(id(GROUP)));
}

#[test]
fn narrow_groups_count_with_the_width_they_can_take() {
    let document = json!({
        "schema": 1,
        "root": ARTICLE,
        "nodes": {
            ARTICLE: {
                "type": "article",
                "children": [TITLE, id(GROUP)],
                "layouts": { "wide": layout(100) }
            },
            TITLE: title(json!({ "wide": frame(0, 40) })),
            id(GROUP): {
                "type": "group",
                "children": [id(GROUP + 1)],
                "layouts": {
                    "wide": {
                        "mode": "auto", "direction": "row", "gap": 0, "padding": 0, "align": "start"
                    }
                },
                "frames": { "wide": frame(100, 1600) }
            },
            id(GROUP + 1): {
                "type": "group",
                "children": [SHAPE],
                "layouts": { "wide": { "mode": "free", "width": 40, "height": 1600 } }
            },
            SHAPE: shape(json!({ "wide": frame(0, 400) }))
        },
        "sources": {}
    });

    assert_eq!(rejected_container(&parse(document), None), None);
}

#[test]
fn heights_are_accepted_up_to_the_limit() {
    let at_limit = wide_canvas(layout(100), frame(ARTICLE_LIMIT - 10, 10));
    let above_limit = wide_canvas(layout(100), frame(ARTICLE_LIMIT - 10, 11));
    assert_eq!(rejected_container(&parse(at_limit), None), None);
    assert_eq!(
        rejected_container(&parse(above_limit), None),
        Some(ARTICLE.to_owned())
    );

    let at_limit = wide_canvas(layout(PROFILE_LIMIT), frame(0, 10));
    let above_limit = wide_canvas(layout(PROFILE_LIMIT + 1), frame(0, 10));
    assert_eq!(rejected_container(&parse_profile(at_limit), None), None);
    assert_eq!(
        rejected_container(&parse_profile(above_limit), None),
        Some(ARTICLE.to_owned())
    );
}

#[test]
fn taller_documents_may_stay_or_shrink_but_not_grow() {
    let with_height = |height| parse(wide_canvas(layout(height), frame(0, 10)));
    let base = with_height(60_000);

    assert_eq!(rejected_container(&with_height(60_000), Some(&base)), None);
    assert_eq!(rejected_container(&with_height(55_000), Some(&base)), None);
    assert_eq!(
        rejected_container(&with_height(60_001), Some(&base)),
        Some(ARTICLE.to_owned())
    );
}

#[test]
fn every_layout_is_compared_with_its_own_base() {
    let with_compact = |height| {
        let frames = json!({ "compact": frame(0, 10), "wide": frame(0, 10) });
        parse(canvas(
            json!({ "compact": layout(height), "wide": layout(90_000) }),
            frames.clone(),
            frames,
        ))
    };

    assert_eq!(
        rejected_container(&with_compact(400), Some(&with_compact(300))),
        None
    );
    assert_eq!(
        rejected_container(&with_compact(60_000), Some(&with_compact(300))),
        Some(ARTICLE.to_owned())
    );
}

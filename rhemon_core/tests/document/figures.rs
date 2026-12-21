// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{Breakpoint, CanvasKey, ErrorCode};
use serde_json::{Value, json};

use crate::fixtures::*;

const SHAPES: [&str; 16] = [
    "rectangle",
    "ellipse",
    "triangle",
    "right-triangle",
    "diamond",
    "parallelogram",
    "trapezoid",
    "pentagon",
    "hexagon",
    "octagon",
    "star",
    "arrow",
    "double-arrow",
    "chevron",
    "cross",
    "speech-bubble",
];

fn with_figure(fields: Value) -> Value {
    let mut document = article();
    document["nodes"][FIGURE]
        .as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    document
}

fn crop(x: f64, y: f64, width: f64, height: f64) -> Value {
    with_figure(json!({ "crop": { "x": x, "y": y, "width": width, "height": height } }))
}

#[test]
fn round_trips_cropped_figures_in_canonical_form() {
    let document = with_figure(json!({
        "crop": { "x": 0.25, "y": 0, "width": 0.5, "height": 1 }, "fit": "contain"
    }));
    assert_eq!(round_trip(document.clone()), document);

    assert_eq!(round_trip(crop(0.0, 0.0, 1.0, 1.0)), article());
}

#[test]
fn rejects_invalid_crops_and_fits() {
    for document in [
        crop(-0.1, 0.0, 0.5, 0.5),
        crop(0.0, 0.0, 0.009, 0.5),
        crop(0.6, 0.0, 0.5, 0.5),
        crop(0.0, 0.6, 0.5, 0.5),
        with_figure(json!({ "crop": { "x": 0, "y": 0, "width": 1 } })),
        with_figure(json!({ "crop": [0, 0, 1, 1] })),
        with_figure(json!({ "fit": "cover" })),
    ] {
        assert_rejected(document, ErrorCode::InvalidFigure);
    }
    parse(crop(0.7, 0.1, 0.3 + 1e-7, 0.9));
}

#[test]
fn accepts_unknown_crop_fields_only_from_the_base() {
    let full = json!({ "x": 0, "y": 0, "width": 1, "height": 1, "rotation": 90 });

    assert_unknown_content_needs_base(with_figure(json!({ "crop": full })), article());
}

#[test]
fn measures_every_shape_kind_by_its_bounding_box() {
    for shape in SHAPES {
        let mut document = article_with_wide_layout();
        document["nodes"][SHAPE]["shape"] = json!(shape);
        document["nodes"][SHAPE]["frames"]["wide"] =
            json!({ "x": 0, "y": 3000, "width": 100, "height": 100, "rotation": 45, "z": 0 });
        assert_eq!(round_trip(document.clone()), document, "{shape}");

        let key = CanvasKey {
            container: ARTICLE.parse().unwrap(),
            breakpoint: Breakpoint::Wide,
        };
        let expected = if shape == "ellipse" { 3100 } else { 3121 };
        assert_eq!(parse(document).canvas_heights()[&key], expected, "{shape}");
    }
}

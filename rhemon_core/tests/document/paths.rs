// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    Document, DocumentKind, ErrorCode, NodeKind, PassageRole, ValidationLevel,
    limits::{MAX_DOCUMENT_PATH_POINTS, MAX_PATH_POINTS},
};
use serde_json::{Value, json};

use crate::fixtures::*;

const PATH: &str = "00000000-0000-7000-8000-000000000300";
const GROUP: &str = "00000000-0000-7000-8000-000000000301";

fn path() -> Value {
    json!({
        "type": "path",
        "width": 120,
        "height": 80.5,
        "points": [
            { "x": 0, "y": 40, "out": { "x": 20, "y": -40 } },
            { "x": 60.25, "y": 0, "in": { "x": -20, "y": 0 }, "out": { "x": 20, "y": 0 } },
            { "x": 120, "y": 80.5 }
        ],
        "closed": true,
        "fill": "#ffcc0080",
        "stroke": { "color": "#1a1a1a", "width": 2.5 },
        "frames": { "wide": { "x": 10, "y": 900, "width": 120, "height": 80.5, "z": 3 } }
    })
}

fn with_path(path: Value) -> Value {
    let mut document = article_with_wide_layout();
    document["nodes"][PATH] = path;
    document["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(PATH));
    document
}

fn changed(change: impl FnOnce(&mut Value)) -> Value {
    let mut path = path();
    change(&mut path);
    with_path(path)
}

fn assert_rejected(document: Value, code: ErrorCode) {
    assert_eq!(rejection(document.clone()), code);
    let draft = Document::from_value_with(document, DocumentKind::Article, ValidationLevel::Draft);
    assert_eq!(draft.unwrap_err().code(), code);
}

fn line(points: usize) -> Value {
    let points: Vec<Value> = (0..points)
        .map(|x| json!({ "x": x % 100, "y": 0 }))
        .collect();
    let mut path = path();
    path["points"] = json!(points);
    path
}

#[test]
fn round_trips_paths_in_canonical_form() {
    let document = with_path(path());
    assert_eq!(round_trip(document.clone()), document);

    let defaults = round_trip(changed(|path| {
        path["closed"] = json!(false);
        path["alt"] = json!("");
        path["width"] = json!(120.0);
        path.as_object_mut().unwrap().remove("fill");
    }));
    let node = &defaults["nodes"][PATH];
    assert!(node.get("closed").is_none());
    assert!(node.get("alt").is_none());
    assert!(node["width"].is_i64());
}

#[test]
fn rejects_invalid_paths() {
    type Change = fn(&mut Value);
    let changes: [Change; 17] = [
        |path| path["width"] = json!(0),
        |path| path["height"] = json!(100_001),
        |path| path["points"] = json!("M0 0L10 10"),
        |path| path["points"] = json!([{ "x": 0, "y": 0 }]),
        |path| path["points"][0] = json!([0, 0]),
        |path| path["points"][0]["x"] = json!("0"),
        |path| path["points"][0]["y"] = json!(-100_001),
        |path| path["points"][0]["out"] = json!({ "x": 1 }),
        |path| path["points"][0]["out"]["x"] = json!(1e300),
        |path| path["points"][0]["in"] = json!(null),
        |path| path["closed"] = json!(false),
        |path| path["fill"] = json!("url(#pattern)"),
        |path| path["stroke"]["color"] = json!("red;background:url(https://example.org)"),
        |path| path["stroke"]["width"] = json!(0),
        |path| path["stroke"]["width"] = json!(1_001),
        |path| path["stroke"] = json!("#000000"),
        |path| path["alt"] = json!("  "),
    ];
    for change in changes {
        assert_rejected(changed(change), ErrorCode::InvalidPath);
    }
}

#[test]
fn limits_points_per_path_and_document() {
    parse(with_path(line(MAX_PATH_POINTS)));
    assert_rejected(
        with_path(line(MAX_PATH_POINTS + 1)),
        ErrorCode::LimitExceeded,
    );

    let mut document = article();
    let path_count = MAX_DOCUMENT_PATH_POINTS / MAX_PATH_POINTS + 1;
    for path in (1_000..).map(id).take(path_count) {
        document["nodes"][&path] = line(MAX_PATH_POINTS);
        document["nodes"][&path]
            .as_object_mut()
            .unwrap()
            .remove("frames");
        document["nodes"][ARTICLE]["children"]
            .as_array_mut()
            .unwrap()
            .push(json!(path));
    }
    assert_rejected(document, ErrorCode::LimitExceeded);
}

#[test]
fn places_paths_like_other_elements() {
    let without_frame = changed(|path| {
        path.as_object_mut().unwrap().remove("frames");
    });
    assert_rejected(without_frame.clone(), ErrorCode::MissingFrame);

    let mut grouped = without_frame;
    grouped["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .pop();
    grouped["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(GROUP));
    grouped["nodes"][GROUP] = json!({
        "type": "group",
        "children": [PATH],
        "layouts": { "wide": {
            "mode": "auto", "direction": "row", "gap": 16, "padding": 8, "align": "center"
        } },
        "frames": { "wide": { "x": 0, "y": 900, "width": 300, "height": 100, "z": 0 } }
    });
    assert_eq!(round_trip(grouped.clone()), grouped);

    grouped["nodes"][PATH]["frames"] = path()["frames"].clone();
    assert_rejected(grouped, ErrorCode::FrameWithoutLayout);
}

#[test]
fn reads_only_described_paths() {
    let decorative = parse(with_path(path()));
    assert!(
        decorative
            .reading_order()
            .all(|(id, _)| id.to_string() != PATH)
    );

    let described = parse(changed(|path| path["alt"] = json!("A hand-drawn leaf")));
    let (id, node) = described.reading_order().last().unwrap();
    assert_eq!(id.to_string(), PATH);
    assert!(matches!(node.kind, NodeKind::Path(_)));
    let passage = described.text_passages().pop().unwrap();
    assert_eq!(passage.role, PassageRole::AlternativeText);
    assert_eq!(passage.text, "A hand-drawn leaf");
}

#[test]
fn accepts_unknown_path_fields_only_from_the_base() {
    let base = parse(with_path(path()));
    let changes: [fn(&mut Value); 4] = [
        |path| path["blend"] = json!("multiply"),
        |path| path["points"][1]["pressure"] = json!(0.5),
        |path| path["points"][1]["in"]["mode"] = json!("mirrored"),
        |path| path["stroke"]["cap"] = json!("square"),
    ];
    for change in changes {
        let document = changed(change);
        assert_eq!(round_trip(document.clone()), document);
        let extended = parse(document);
        assert_eq!(
            extended
                .check_unknown_content(Some(&base))
                .unwrap_err()
                .code(),
            ErrorCode::UnknownContent
        );
        extended.check_unknown_content(Some(&extended)).unwrap();
    }
}

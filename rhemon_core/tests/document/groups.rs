// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    AutoAlign, AutoDirection, Breakpoint, Diagnostic, Document, DocumentKind, ErrorCode,
    LayoutKind, NodeKind, ValidationLevel,
    limits::{MAX_NODES, MAX_TREE_DEPTH},
};
use serde_json::{Value, json};

use crate::fixtures::*;

const GROUP: &str = "00000000-0000-7000-8000-000000000200";
const GROUP_TEXT: &str = "00000000-0000-7000-8000-000000000201";
const GROUP_PARAGRAPH: &str = "00000000-0000-7000-8000-000000000202";
const GROUP_SHAPE: &str = "00000000-0000-7000-8000-000000000203";

fn frame(x: i32, y: i32) -> Value {
    json!({ "x": x, "y": y, "width": 100, "height": 40, "z": 0 })
}

fn auto_layout() -> Value {
    json!({ "mode": "auto", "direction": "row", "gap": 16, "padding": 8, "align": "stretch" })
}

fn with_group(layouts: Option<Value>, child_frames: Option<Value>) -> Value {
    let mut document = article_with_wide_layout();
    let mut group = json!({
        "type": "group",
        "children": [GROUP_TEXT, GROUP_SHAPE],
        "frames": { "wide": frame(40, 900) }
    });
    if let Some(layouts) = layouts {
        group["layouts"] = layouts;
    }
    document["nodes"][GROUP] = group;
    document["nodes"][GROUP_TEXT] = paragraph_node(
        GROUP_PARAGRAPH,
        json!([{ "type": "text", "text": "Grouped" }]),
    );
    document["nodes"][GROUP_SHAPE] =
        json!({ "type": "shape", "shape": "ellipse", "fill": "#ff9900" });
    if let Some(frames) = child_frames {
        document["nodes"][GROUP_TEXT]["frames"] = frames.clone();
        document["nodes"][GROUP_SHAPE]["frames"] = frames;
    }
    document["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(GROUP));
    document
}

fn free_group() -> Value {
    with_group(
        Some(json!({ "wide": { "mode": "free", "width": 400, "height": 200 } })),
        Some(json!({ "wide": frame(10, 10) })),
    )
}

fn assert_rejected(document: Value, code: ErrorCode) {
    assert_eq!(rejection(document.clone()), code);
    let draft = Document::from_value_with(document, DocumentKind::Article, ValidationLevel::Draft);
    assert_eq!(draft.unwrap_err().code(), code);
}

fn with_group_layout(layout: Value) -> Value {
    with_group(Some(json!({ "wide": layout })), None)
}

#[test]
fn round_trips_groups_in_canonical_form() {
    let free = free_group();
    assert_eq!(round_trip(free.clone()), free);

    let auto = with_group(Some(json!({ "wide": auto_layout() })), None);
    assert_eq!(round_trip(auto.clone()), auto);

    let mut empty_layouts = with_group(Some(json!({})), None);
    let canonical = round_trip(empty_layouts.clone());
    empty_layouts["nodes"][GROUP]
        .as_object_mut()
        .unwrap()
        .remove("layouts");
    assert_eq!(canonical, empty_layouts);
}

#[test]
fn reads_group_layouts() {
    let document = parse(with_group(
        Some(json!({
            "wide": auto_layout(),
            "compact": { "mode": "free", "width": 1, "height": 1 }
        })),
        Some(json!({ "compact": frame(0, 0) })),
    ));
    let group = document.node(GROUP.parse().unwrap()).unwrap();

    assert!(group.kind.is_layout_container() && group.kind.is_placeable());
    assert!(group.kind.is_container() && !group.kind.is_presentation());
    let layouts = group.kind.layouts().unwrap();
    assert_eq!(
        layouts[&Breakpoint::Wide].kind,
        LayoutKind::Auto {
            direction: AutoDirection::Row,
            gap: 16,
            padding: 8,
            align: AutoAlign::Stretch,
        }
    );
    assert_eq!(
        layouts[&Breakpoint::Compact].kind,
        LayoutKind::Free {
            width: 1,
            height: 1,
            padding_bottom: 0
        }
    );
}

#[test]
fn groups_need_frames_in_free_containers() {
    let mut unframed = free_group();
    unframed["nodes"][GROUP]
        .as_object_mut()
        .unwrap()
        .remove("frames");

    assert_rejected(unframed, ErrorCode::MissingFrame);
}

#[test]
fn frames_follow_the_nearest_layout_container() {
    let mut missing_child_frame = free_group();
    missing_child_frame["nodes"][GROUP_TEXT]
        .as_object_mut()
        .unwrap()
        .remove("frames");
    assert_rejected(missing_child_frame, ErrorCode::MissingFrame);

    let mut foreign_breakpoint = free_group();
    foreign_breakpoint["nodes"][ARTICLE]["layouts"]["medium"] =
        json!({ "mode": "free", "width": 800, "height": 2000 });
    for id in PLACEABLE_NODES.into_iter().chain([GROUP]) {
        foreign_breakpoint["nodes"][id]["frames"]["medium"] = frame(0, 0);
    }
    assert!(Document::from_value(foreign_breakpoint.clone()).is_ok());
    foreign_breakpoint["nodes"][GROUP_TEXT]["frames"]["medium"] = frame(0, 0);
    assert_rejected(foreign_breakpoint, ErrorCode::FrameWithoutLayout);

    let flow = with_group(None, None);
    assert!(Document::from_value(flow).is_ok());
    let framed_flow = with_group(None, Some(json!({ "wide": frame(0, 0) })));
    assert_rejected(framed_flow, ErrorCode::FrameWithoutLayout);
}

#[test]
fn auto_layouts_place_their_children() {
    assert!(Document::from_value(with_group_layout(auto_layout())).is_ok());

    let framed = with_group(
        Some(json!({ "wide": auto_layout() })),
        Some(json!({ "wide": frame(0, 0) })),
    );
    assert_rejected(framed, ErrorCode::FrameWithoutLayout);
}

#[test]
fn unknown_group_layout_modes_neither_require_nor_forbid_frames() {
    let unknown = json!({ "wide": { "mode": "stack", "spacing": 4 } });

    assert!(Document::from_value(with_group(Some(unknown.clone()), None)).is_ok());
    assert!(
        Document::from_value(with_group(
            Some(unknown),
            Some(json!({ "wide": frame(0, 0) }))
        ))
        .is_ok()
    );
}

#[test]
fn validates_auto_layouts() {
    let with = |key: &str, value: Value| {
        let mut layout = auto_layout();
        layout[key] = value;
        with_group_layout(layout)
    };
    let without = |key: &str| {
        let mut layout = auto_layout();
        layout.as_object_mut().unwrap().remove(key);
        with_group_layout(layout)
    };
    for document in [
        with("direction", json!("diagonal")),
        with("direction", json!(1)),
        with("gap", json!(-1)),
        with("gap", json!(1001)),
        with("gap", json!(1.5)),
        with("padding", json!(1001)),
        with("align", json!("baseline")),
        without("direction"),
        without("gap"),
        without("padding"),
        without("align"),
    ] {
        assert_rejected(document, ErrorCode::InvalidLayout);
    }
    for (gap, padding) in [(0, 0), (1000, 1000)] {
        let mut layout = auto_layout();
        layout["gap"] = json!(gap);
        layout["padding"] = json!(padding);
        assert!(Document::from_value(with_group_layout(layout)).is_ok());
    }
    for direction in ["row", "column"] {
        for align in ["start", "center", "end", "stretch"] {
            let mut layout = auto_layout();
            layout["direction"] = json!(direction);
            layout["align"] = json!(align);
            assert!(Document::from_value(with_group_layout(layout)).is_ok());
        }
    }
}

#[test]
fn preserves_unknown_auto_layout_fields() {
    let mut layout = auto_layout();
    layout["wrap"] = json!(true);
    let document = with_group_layout(layout);

    assert_eq!(round_trip(document.clone()), document);
}

#[test]
fn articles_cannot_use_auto_layouts() {
    let mut document = article();
    document["nodes"][ARTICLE]["layouts"] = json!({ "compact": auto_layout() });

    assert_rejected(document, ErrorCode::InvalidLayout);
}

#[test]
fn limits_free_group_widths() {
    let free = |width: u32| {
        with_group(
            Some(json!({ "wide": { "mode": "free", "width": width, "height": 10 } })),
            Some(json!({ "wide": frame(0, 0) })),
        )
    };

    assert!(Document::from_value(free(1)).is_ok());
    assert!(Document::from_value(free(4000)).is_ok());
    assert_rejected(free(0), ErrorCode::InvalidLayout);
    assert_rejected(free(4001), ErrorCode::InvalidLayout);
}

#[test]
fn groups_hold_content_but_no_structure() {
    let mut nested = with_group(None, None);
    nested["nodes"][&id(300)] = json!({ "type": "group", "children": [] });
    nested["nodes"][GROUP]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(id(300)));
    assert!(Document::from_value(nested).is_ok());

    let mut with_heading = with_group(None, None);
    with_heading["nodes"][&id(300)] = heading("Grouped heading");
    with_heading["nodes"][GROUP]["children"] = json!([GROUP_TEXT, GROUP_SHAPE, id(300)]);
    assert_rejected(with_heading, ErrorCode::MisplacedHeading);

    let mut with_section = with_group(None, None);
    with_section["nodes"][GROUP]["children"] = json!([GROUP_TEXT, GROUP_SHAPE, HISTORY]);
    with_section["nodes"][ARTICLE]["children"] = json!([TITLE, INTRO, FIGURE, FACTS, SHAPE, GROUP]);
    assert_rejected(with_section, ErrorCode::InvalidChildren);

    let mut with_layouts_on_section = with_group(None, None);
    with_layouts_on_section["nodes"][HISTORY]["layouts"] = json!({});
    assert_rejected(with_layouts_on_section, ErrorCode::InvalidLayout);
}

#[test]
fn reads_group_children_in_tree_order() {
    let document = parse(with_group(None, None));
    let order: Vec<String> = document
        .reading_order()
        .map(|(id, _)| id.to_string())
        .collect();

    assert_eq!(
        order[order.len() - 2..],
        [GROUP.to_owned(), GROUP_TEXT.to_owned()]
    );
    assert!(matches!(
        document.node(GROUP.parse().unwrap()).unwrap().kind,
        NodeKind::Group { .. }
    ));
}

#[test]
fn groups_count_towards_the_tree_depth() {
    let mut document = article();
    let groups: Vec<String> = (0..MAX_TREE_DEPTH as u32)
        .map(|index| id(400 + index))
        .collect();
    for (index, group) in groups.iter().enumerate() {
        let children = groups
            .get(index + 1)
            .map(|child| vec![child])
            .unwrap_or_default();
        document["nodes"][group] = json!({ "type": "group", "children": children });
    }
    document["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(groups[0]));

    assert_rejected(document, ErrorCode::TreeTooDeep);
}

#[test]
fn groups_count_towards_the_node_limit() {
    let mut document = article();
    let existing = document["nodes"].as_object().unwrap().len();
    let groups: Vec<String> = (0..=(MAX_NODES - existing) as u32)
        .map(|index| id(10_000 + index))
        .collect();
    for group in &groups {
        document["nodes"][group] = json!({ "type": "group", "children": [] });
    }
    document["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .extend(groups.iter().map(|group| json!(group)));

    assert_rejected(document, ErrorCode::LimitExceeded);
}

#[test]
fn unknown_nodes_may_move_into_groups() {
    let unknown = id(500);
    let mut base = with_group(None, None);
    base["nodes"][&unknown] = json!({ "type": "widget", "config": { "seed": 7 } });
    base["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(unknown));
    let mut moved = base.clone();
    moved["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .retain(|child| child != &json!(unknown));
    moved["nodes"][GROUP]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(unknown));

    let base = parse(base);
    assert!(parse(moved).check_unknown_content(Some(&base)).is_ok());
}

#[test]
fn unknown_group_layouts_must_come_from_the_base_revision() {
    let unknown = json!({ "wide": { "mode": "stack", "spacing": 4 } });
    let base = parse(with_group(Some(unknown.clone()), None));
    let unchanged = parse(with_group(Some(unknown), None));
    let changed = parse(with_group(
        Some(json!({ "wide": { "mode": "stack", "spacing": 8 } })),
        None,
    ));
    let mut extra_field = auto_layout();
    extra_field["wrap"] = json!(true);
    let new_field = parse(with_group_layout(extra_field));

    assert!(unchanged.check_unknown_content(Some(&base)).is_ok());
    assert_eq!(
        changed
            .check_unknown_content(Some(&base))
            .unwrap_err()
            .code(),
        ErrorCode::UnknownContent
    );
    assert_eq!(
        new_field
            .check_unknown_content(Some(&base))
            .unwrap_err()
            .code(),
        ErrorCode::UnknownContent
    );
    assert!(
        parse(with_group_layout(auto_layout()))
            .check_unknown_content(None)
            .is_ok()
    );
}

#[test]
fn drafts_report_unfinished_content_inside_nested_groups_in_reading_order() {
    let inner = id(600);
    let figure = id(601);
    let facts = id(602);
    let mut document = free_group();
    document["nodes"][GROUP]["children"] = json!([GROUP_TEXT, inner, GROUP_SHAPE]);
    document["nodes"][&inner] = json!({
        "type": "group",
        "children": [figure, facts],
        "layouts": { "wide": auto_layout() },
        "frames": { "wide": frame(10, 60) }
    });
    document["nodes"][&figure] = json!({ "type": "figure", "media": MEDIA, "alt": "" });
    document["nodes"][&facts] = json!({ "type": "facts", "entries": [] });
    document["nodes"][ARTICLE]["children"] =
        json!([TITLE, GROUP, INTRO, HISTORY, FIGURE, FACTS, SHAPE]);
    document["nodes"][HISTORY_HEADING]["content"] = json!([]);

    let validated = Document::from_value_with(
        document.clone(),
        DocumentKind::Article,
        ValidationLevel::Draft,
    )
    .unwrap();
    let diagnostic = |code, location: &str| Diagnostic {
        code,
        location: Some(location.parse().unwrap()),
    };
    assert_eq!(
        validated.diagnostics,
        vec![
            diagnostic(ErrorCode::InvalidFigure, &figure),
            diagnostic(ErrorCode::InvalidNode, &facts),
            diagnostic(ErrorCode::InvalidText, HISTORY_HEADING),
        ]
    );
    assert_eq!(serde_json::to_value(&validated.document).unwrap(), document);
    assert!(Document::from_value(document).is_err());
}

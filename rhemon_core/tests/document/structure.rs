// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    Breakpoint, Document, ErrorCode, LayoutKind, limits::MAX_SECTION_DEPTH,
};
use serde_json::{Value, json};

use crate::fixtures::*;

fn nest_sections(document: &mut Value, depth: usize) {
    let mut parent = ARTICLE.to_owned();
    for level in 0..depth {
        let base = 100 + u32::try_from(level).unwrap() * 3;
        let (section, heading_id, text) = (id(base), id(base + 1), id(base + 2));
        document["nodes"][&section] = json!({ "type": "section", "children": [heading_id, text] });
        document["nodes"][&heading_id] = heading("Nested");
        document["nodes"][&text] = paragraph_node(&id(base + 1000), json!([]));
        document["nodes"][&parent]["children"]
            .as_array_mut()
            .unwrap()
            .push(json!(section));
        parent = section;
    }
}

fn remove_node(document: &mut Value, id: &str) {
    document["nodes"].as_object_mut().unwrap().remove(id);
}

#[test]
fn accepts_a_complete_article() {
    let document = parse(article());

    assert_eq!(document.root().to_string(), ARTICLE);
    assert_eq!(document.nodes().len(), 9);
    assert_eq!(document.sources().len(), 2);
}

#[test]
fn rejects_a_missing_root_node() {
    let mut document = article();
    document["root"] = json!(id(999));

    assert_eq!(rejection(document), ErrorCode::MissingNode);
}

#[test]
fn rejects_a_root_that_is_not_an_article() {
    let mut document = article();
    document["root"] = json!(HISTORY);
    document["nodes"][ARTICLE]["children"] = json!([TITLE, INTRO, FIGURE, FACTS, SHAPE]);
    document["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, HISTORY_TEXT, ARTICLE]);

    assert_eq!(rejection(document), ErrorCode::InvalidRoot);
}

#[test]
fn rejects_a_second_article() {
    let mut document = article();
    document["nodes"][&id(100)] = json!({ "type": "article", "children": [id(101)] });
    document["nodes"][&id(101)] = heading("Second");
    document["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, HISTORY_TEXT, id(100)]);

    assert_eq!(rejection(document), ErrorCode::InvalidRoot);
}

#[test]
fn rejects_missing_children() {
    let mut document = article();
    document["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, HISTORY_TEXT, id(999)]);

    let error = Document::from_value(document).unwrap_err();

    assert_eq!(error.code(), ErrorCode::MissingNode);
    assert_eq!(error.location().unwrap().to_string(), HISTORY);
}

#[test]
fn rejects_orphan_nodes() {
    let mut document = article();
    document["nodes"][&id(100)] = paragraph_node(&id(101), json!([]));

    let error = Document::from_value(document).unwrap_err();

    assert_eq!(error.code(), ErrorCode::OrphanNode);
    assert_eq!(error.location().unwrap().to_string(), id(100));
}

#[test]
fn rejects_nodes_with_multiple_parents() {
    let mut document = article();
    document["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, HISTORY_TEXT, INTRO]);

    assert_eq!(rejection(document), ErrorCode::MultipleParents);
}

#[test]
fn rejects_children_listed_twice() {
    let mut document = article();
    document["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, HISTORY_TEXT, HISTORY_TEXT]);

    assert_eq!(rejection(document), ErrorCode::MultipleParents);
}

#[test]
fn rejects_detached_cycles() {
    let mut document = article();
    document["nodes"][&id(100)] = json!({ "type": "widget", "children": [id(101)] });
    document["nodes"][&id(101)] = json!({ "type": "widget", "children": [id(100)] });

    assert_eq!(rejection(document), ErrorCode::Cycle);
}

#[test]
fn rejects_self_references() {
    let mut document = article();
    document["nodes"][&id(100)] = json!({ "type": "widget", "children": [id(100)] });

    assert_eq!(rejection(document), ErrorCode::Cycle);
}

#[test]
fn rejects_the_root_as_a_child() {
    let mut document = article();
    document["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, HISTORY_TEXT, ARTICLE]);

    assert_eq!(rejection(document), ErrorCode::Cycle);
}

#[test]
fn requires_a_heading_as_the_first_child() {
    let mut article_without_heading = article();
    article_without_heading["nodes"][ARTICLE]["children"] =
        json!([INTRO, TITLE, HISTORY, FIGURE, FACTS, SHAPE]);
    let mut section_without_heading = article();
    section_without_heading["nodes"][HISTORY]["children"] = json!([HISTORY_TEXT]);
    remove_node(&mut section_without_heading, HISTORY_HEADING);
    let mut empty_section = article();
    empty_section["nodes"][HISTORY]["children"] = json!([]);
    remove_node(&mut empty_section, HISTORY_HEADING);
    remove_node(&mut empty_section, HISTORY_TEXT);
    let mut section_without_children = empty_section.clone();
    section_without_children["nodes"][HISTORY] = json!({ "type": "section" });

    for document in [
        article_without_heading,
        section_without_heading,
        empty_section,
        section_without_children,
    ] {
        assert_eq!(rejection(document), ErrorCode::HeadingRequired);
    }
}

#[test]
fn rejects_headings_outside_the_first_position() {
    let mut document = article();
    document["nodes"][&id(100)] = heading("Extra");
    document["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, HISTORY_TEXT, id(100)]);

    let error = Document::from_value(document).unwrap_err();

    assert_eq!(error.code(), ErrorCode::MisplacedHeading);
    assert_eq!(error.location().unwrap().to_string(), id(100));
}

#[test]
fn rejects_headings_inside_unknown_nodes() {
    let mut document = article();
    document["nodes"][&id(100)] = json!({ "type": "carousel", "children": [id(101)] });
    document["nodes"][&id(101)] = heading("Inside");
    document["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(id(100)));

    assert_eq!(rejection(document), ErrorCode::MisplacedHeading);
}

#[test]
fn rejects_sections_inside_unknown_nodes() {
    let mut document = article();
    document["nodes"][&id(100)] = json!({ "type": "carousel", "children": [HISTORY] });
    document["nodes"][ARTICLE]["children"] = json!([TITLE, INTRO, id(100), FIGURE, FACTS, SHAPE]);

    assert_eq!(rejection(document), ErrorCode::InvalidChildren);
}

#[test]
fn accepts_known_nodes_inside_unknown_nodes() {
    let mut document = article();
    document["nodes"][&id(100)] = json!({ "type": "carousel", "children": [FIGURE, id(101)] });
    document["nodes"][&id(101)] = json!({ "type": "slide" });
    document["nodes"][ARTICLE]["children"] = json!([TITLE, INTRO, HISTORY, id(100), FACTS, SHAPE]);

    assert!(Document::from_value(document).is_ok());
}

#[test]
fn limits_section_depth() {
    let mut deepest_allowed = article();
    nest_sections(&mut deepest_allowed, MAX_SECTION_DEPTH);
    let mut too_deep = article();
    nest_sections(&mut too_deep, MAX_SECTION_DEPTH + 1);

    assert!(Document::from_value(deepest_allowed).is_ok());
    assert_eq!(rejection(too_deep), ErrorCode::SectionTooDeep);
}

#[test]
fn rejects_children_on_leaf_nodes() {
    let mut document = article();
    document["nodes"][INTRO]["children"] = json!([]);

    assert_eq!(rejection(document), ErrorCode::InvalidChildren);
}

#[test]
fn rejects_malformed_children() {
    let mut not_an_array = article();
    not_an_array["nodes"][HISTORY]["children"] = json!(HISTORY_HEADING);
    let mut invalid_id = article();
    invalid_id["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, 7]);

    assert_eq!(rejection(not_an_array), ErrorCode::InvalidChildren);
    assert_eq!(rejection(invalid_id), ErrorCode::InvalidId);
}

#[test]
fn accepts_frames_for_every_placeable_node() {
    let document = parse(article_with_wide_layout());
    let layouts = document.node(document.root()).unwrap().kind.layouts();

    assert_eq!(
        layouts.unwrap()[&Breakpoint::Wide].kind,
        LayoutKind::Free {
            width: 1200,
            height: 2400,
            padding_bottom: 0,
            column_grid: None
        }
    );
}

#[test]
fn rejects_medium_frames_without_an_own_medium_layout() {
    let mut document = article_with_wide_layout();
    document["nodes"][SHAPE]["frames"]["medium"] =
        json!({ "x": 0, "y": 0, "width": 10, "height": 10, "z": 0 });

    assert_eq!(rejection(document), ErrorCode::FrameWithoutLayout);
}

#[test]
fn applies_the_article_layout_to_nodes_inside_sections_and_unknown_nodes() {
    let mut document = article_with_wide_layout();
    document["nodes"][&id(100)] = json!({ "type": "carousel", "children": [FIGURE] });
    document["nodes"][ARTICLE]["children"] = json!([TITLE, INTRO, HISTORY, id(100), FACTS, SHAPE]);
    let mut figure_without_frame = document.clone();
    figure_without_frame["nodes"][FIGURE]
        .as_object_mut()
        .unwrap()
        .remove("frames");
    let mut heading_without_frame = article_with_wide_layout();
    heading_without_frame["nodes"][HISTORY_HEADING]
        .as_object_mut()
        .unwrap()
        .remove("frames");

    assert!(Document::from_value(document).is_ok());
    assert_eq!(rejection(figure_without_frame), ErrorCode::MissingFrame);
    assert_eq!(rejection(heading_without_frame), ErrorCode::MissingFrame);
}

#[test]
fn unknown_layout_modes_neither_require_nor_forbid_frames() {
    let mut without_frames = article();
    without_frames["nodes"][ARTICLE]["layouts"] = json!({ "compact": { "mode": "stack" } });
    let mut with_frame = without_frames.clone();
    with_frame["nodes"][SHAPE]["frames"] =
        json!({ "compact": { "x": 0, "y": 0, "width": 10, "height": 10, "z": 0 } });

    assert!(Document::from_value(without_frames).is_ok());
    assert!(Document::from_value(with_frame).is_ok());
}

#[test]
fn only_articles_may_carry_layouts() {
    let layouts = json!({ "wide": { "mode": "free", "width": 1200, "height": 2400 } });
    let mut on_section = article();
    on_section["nodes"][HISTORY]["layouts"] = layouts.clone();
    let mut on_text = article();
    on_text["nodes"][INTRO]["layouts"] = layouts.clone();
    let mut on_unknown = article();
    on_unknown["nodes"][&id(100)] = json!({ "type": "cluster", "layouts": layouts });
    on_unknown["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(id(100)));

    assert_eq!(rejection(on_section), ErrorCode::InvalidLayout);
    assert_eq!(rejection(on_text), ErrorCode::InvalidLayout);
    assert!(Document::from_value(on_unknown).is_ok());
}

#[test]
fn ignores_document_level_layouts() {
    let mut document = article();
    document["layouts"] = json!({ "wide": { "width": 1200, "height": 2400 } });
    document["nodes"][SHAPE]["frames"] =
        json!({ "wide": { "x": 0, "y": 0, "width": 10, "height": 10, "z": 0 } });

    assert_eq!(rejection(document), ErrorCode::FrameWithoutLayout);
}

#[test]
fn requires_frames_for_placeable_nodes_when_a_layout_exists() {
    let mut document = article_with_wide_layout();
    document["nodes"][SHAPE]
        .as_object_mut()
        .unwrap()
        .remove("frames");

    let error = Document::from_value(document).unwrap_err();

    assert_eq!(error.code(), ErrorCode::MissingFrame);
    assert_eq!(error.location().unwrap().to_string(), SHAPE);
}

#[test]
fn rejects_frames_without_a_layout() {
    let mut document = article_with_wide_layout();
    document["nodes"][SHAPE]["frames"]["compact"] =
        json!({ "x": 0, "y": 0, "width": 10, "height": 10, "z": 0 });

    assert_eq!(rejection(document), ErrorCode::FrameWithoutLayout);
}

#[test]
fn rejects_frames_on_articles_and_sections() {
    let mut document = article_with_wide_layout();
    document["nodes"][HISTORY]["frames"] =
        json!({ "wide": { "x": 0, "y": 0, "width": 10, "height": 10, "z": 0 } });

    assert_eq!(rejection(document), ErrorCode::InvalidFrame);
}

#[test]
fn unknown_nodes_may_omit_frames_but_not_use_missing_layouts() {
    let mut without_frames = article_with_wide_layout();
    without_frames["nodes"][&id(100)] = json!({ "type": "widget" });
    without_frames["nodes"][ARTICLE]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(id(100)));
    let mut with_foreign_frame = without_frames.clone();
    with_foreign_frame["nodes"][&id(100)]["frames"] =
        json!({ "medium": { "x": 0, "y": 0, "width": 10, "height": 10, "z": 0 } });

    assert!(Document::from_value(without_frames).is_ok());
    assert_eq!(rejection(with_foreign_frame), ErrorCode::FrameWithoutLayout);
}

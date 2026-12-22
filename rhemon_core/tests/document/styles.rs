// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    DraftStep, ErrorCode, IdMapping, RedactionPlan, RedactionTargets, remap_ids,
};
use serde_json::{Value, json};

use crate::{
    fixtures::*,
    redaction::{assert_secret_gone, ids, redacted, redaction_of},
    redaction_drafts::{Setup, serialized},
    remap::id_of,
};

const BACKGROUND_MEDIA: &str = "00000000-0000-7000-8000-000000000031";
const ELEMENT: &str = "00000000-0000-7000-8000-000000000a50";
const TARGET: &str = "00000000-0000-7000-8000-000000000a51";
const SECRET_NOTE: &str = "secret note";

fn background() -> Value {
    json!({
        "color": "#ffffff",
        "gradient": {
            "type": "linear",
            "angle": 45.5,
            "stops": [
                { "color": "#000000", "position": 0 },
                { "color": "#ffffff80", "position": 0.5 },
                { "color": "#ffffff", "position": 0.5 }
            ]
        },
        "image": {
            "media": BACKGROUND_MEDIA, "fit": "cover", "x": 0.25, "y": 1, "scale": 2, "opacity": 0.4
        }
    })
}

fn style() -> Value {
    json!({
        "typography": {
            "font": "serif",
            "size": 18,
            "weight": 700,
            "lineHeight": 1.4,
            "letterSpacing": -0.05,
            "align": "justify",
            "paragraphSpacing": 12,
            "color": "#101010"
        },
        "background": background(),
        "border": { "color": "#333333", "width": 1.5, "line": "dotted" },
        "radius": 12,
        "padding": 24,
        "shadows": [{ "x": 0, "y": 4, "blur": 12, "spread": -2, "color": "#00000040" }]
    })
}

fn styled(node: &str, style: Value) -> Value {
    let mut document = article();
    document["nodes"][node]["style"] = style;
    document
}

fn changed(change: impl FnOnce(&mut Value)) -> Value {
    let mut style = style();
    change(&mut style);
    styled(INTRO, style)
}

fn node_of_type(node_type: &str) -> Value {
    match node_type {
        "heading" => heading("Styled"),
        "text" => paragraph_node(&id(0xa60), json!([])),
        "table" => json!({
            "type": "table", "columns": [{}],
            "rows": [{ "cells": [{ "id": id(0xa61), "content": [] }] }]
        }),
        "formula" => json!({ "type": "formula", "tex": "x" }),
        "chart" => json!({
            "type": "chart", "chart": "bar", "title": "T", "categories": ["A"],
            "series": [{ "name": "", "values": [1] }]
        }),
        "group" => json!({ "type": "group", "children": [] }),
        "figure" => json!({ "type": "figure", "media": MEDIA, "alt": "Alt" }),
        "ellipse" => json!({ "type": "shape", "shape": "ellipse", "fill": "#000000" }),
        "path" => json!({
            "type": "path", "width": 1, "height": 1, "points": [{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }]
        }),
        "connector" => json!({
            "type": "connector", "from": { "node": FIGURE }, "to": { "node": FACTS },
            "stroke": { "color": "#000000", "width": 1 }
        }),
        _ => json!({ "type": node_type }),
    }
}

#[test]
fn round_trips_styles_in_canonical_form() {
    let document = styled(INTRO, style());
    assert_eq!(round_trip(document.clone()), document);

    let radial = changed(|style| {
        style["background"]["gradient"] = json!({
            "type": "radial", "x": 0.5, "y": 0, "radius": 1.5,
            "stops": [
                { "color": "#000000", "position": 0 }, { "color": "#ffffff", "position": 1 }
            ]
        });
    });
    assert_eq!(round_trip(radial.clone()), radial);
}

#[test]
fn omits_default_style_values() {
    let defaults = round_trip(styled(
        INTRO,
        json!({
            "typography": {},
            "background": {
                "image": {
                    "media": BACKGROUND_MEDIA, "fit": "tile",
                    "x": 0.5, "y": 0.5, "scale": 1, "opacity": 1.0
                }
            },
            "radius": 0,
            "padding": 0.0,
            "shadows": []
        }),
    ));
    assert_eq!(
        defaults["nodes"][INTRO]["style"],
        json!({ "background": { "image": { "media": BACKGROUND_MEDIA, "fit": "tile" } } })
    );
    assert_eq!(
        round_trip(styled(INTRO, json!({ "background": {}, "typography": {} }))),
        article()
    );
}

#[test]
fn rejects_invalid_styles() {
    let changes: [fn(&mut Value); 24] = [
        |style| style["typography"]["font"] = json!("Comic Sans"),
        |style| style["typography"]["size"] = json!(5),
        |style| style["typography"]["weight"] = json!(450),
        |style| style["typography"]["weight"] = json!(1000),
        |style| style["typography"]["lineHeight"] = json!(4.1),
        |style| style["typography"]["letterSpacing"] = json!(-0.3),
        |style| style["typography"]["align"] = json!("left"),
        |style| style["typography"]["paragraphSpacing"] = json!(401),
        |style| style["typography"]["color"] = json!("black"),
        |style| style["background"]["color"] = json!("url(https://example.org)"),
        |style| style["background"]["gradient"]["type"] = json!("conic"),
        |style| style["background"]["gradient"]["angle"] = json!(361),
        |style| style["background"]["gradient"]["stops"] = json!([]),
        |style| style["background"]["gradient"]["stops"][0]["position"] = json!(0.9),
        |style| style["background"]["gradient"]["stops"][2]["position"] = json!(1.1),
        |style| style["background"]["image"]["fit"] = json!("fill"),
        |style| style["background"]["image"]["x"] = json!(1.5),
        |style| style["background"]["image"]["scale"] = json!(0),
        |style| style["background"]["image"]["opacity"] = json!(2),
        |style| style["border"]["width"] = json!(0),
        |style| style["border"]["line"] = json!("solid"),
        |style| style["radius"] = json!(-1),
        |style| style["padding"] = json!(1_001),
        |style| style["shadows"][0]["blur"] = json!(-1),
    ];
    for change in changes {
        assert_rejected(changed(change), ErrorCode::InvalidStyle);
    }
    assert_rejected(styled(INTRO, json!("bold")), ErrorCode::InvalidStyle);
    assert_rejected(
        changed(|style| style["background"]["image"]["media"] = json!("logo.png")),
        ErrorCode::InvalidId,
    );
    let shadow = style()["shadows"][0].clone();
    assert_rejected(
        changed(|style| style["shadows"] = json!(vec![shadow; 9])),
        ErrorCode::LimitExceeded,
    );
    let stop = json!({ "color": "#000000", "position": 0 });
    assert_rejected(
        changed(|style| style["background"]["gradient"]["stops"] = json!(vec![stop; 17])),
        ErrorCode::LimitExceeded,
    );
}

#[test]
fn accepts_only_the_style_groups_of_a_node_type() {
    let all = [
        "typography",
        "background",
        "border",
        "radius",
        "padding",
        "shadows",
    ];
    let box_groups = ["background", "border", "radius", "shadows"];
    let cases: [(&str, &[&str]); 11] = [
        ("text", &all),
        ("table", &all),
        ("formula", &all),
        ("chart", &all[1..]),
        ("group", &box_groups),
        ("figure", &["border", "radius", "shadows"]),
        ("ellipse", &["background", "border", "shadows"]),
        ("path", &["shadows"]),
        ("connector", &[]),
        ("redacted", &[]),
        ("article", &["background"]),
    ];
    for (node_type, accepted) in cases {
        for group in all {
            let mut value = style()[group].clone();
            if node_type == "ellipse" && group == "background" {
                value.as_object_mut().unwrap().remove("color");
            }
            let style = json!({ group: value });
            let document = if node_type == "article" {
                styled(ARTICLE, style)
            } else {
                let mut node = node_of_type(node_type);
                node["style"] = style;
                with_element(article(), ELEMENT, node)
            };
            if accepted.contains(&group) {
                assert_eq!(
                    round_trip(document.clone()),
                    document,
                    "{node_type} {group}"
                );
            } else {
                assert_rejected(document, ErrorCode::InvalidStyle);
            }
        }
    }
    parse(styled(TITLE, style()));
    parse(styled(FACTS, style()));
    parse(styled(SHAPE, json!({ "radius": 4 })));
    assert_rejected(
        styled(SHAPE, json!({ "background": { "color": "#ffffff" } })),
        ErrorCode::InvalidStyle,
    );
    assert_rejected(styled(HISTORY, json!({})), ErrorCode::InvalidStyle);
}

#[test]
fn accepts_unknown_style_fields_only_from_the_base() {
    let changes: [fn(&mut Value); 8] = [
        |style| style["filter"] = json!("blur"),
        |style| style["typography"]["caps"] = json!(true),
        |style| style["background"]["blend"] = json!("multiply"),
        |style| style["background"]["gradient"]["space"] = json!("oklch"),
        |style| style["background"]["gradient"]["stops"][1]["hint"] = json!(0.2),
        |style| style["background"]["image"]["repeat"] = json!("x"),
        |style| style["border"]["sides"] = json!(["top"]),
        |style| style["shadows"][0]["inset"] = json!(true),
    ];
    for change in changes {
        assert_unknown_content_needs_base(changed(change), styled(INTRO, style()));
    }
    let mut moved = style();
    moved["border"]["blend"] = json!("multiply");
    let mut base = style();
    base["background"]["blend"] = json!("multiply");
    assert_unknown_content_needs_base(styled(INTRO, moved), styled(INTRO, base));

    let unknown = with_element(
        article(),
        ELEMENT,
        json!({ "type": "widget", "style": "dark" }),
    );
    assert_unknown_content_needs_base(unknown, article());
}

#[test]
fn lists_the_media_of_figures_and_backgrounds() {
    let document = parse(changed(|_| {}));
    let media_of = |id: &str| document.node(id_of(id)).unwrap().media_references();

    assert_eq!(media_of(FIGURE), [id_of(MEDIA)]);
    assert_eq!(media_of(INTRO), [id_of(BACKGROUND_MEDIA)]);
    assert!(media_of(TITLE).is_empty());
}

#[test]
fn redacted_nodes_lose_their_style_and_retire_its_media() {
    let mut table = node_of_type("table");
    table["style"] = style();
    let source = with_element(article(), TARGET, table);

    let outcome = redacted(source, &[TARGET]);

    assert_eq!(outcome.node(TARGET), &json!({ "type": "redacted" }));
    assert_eq!(outcome.plan.media, ids(&[BACKGROUND_MEDIA]));
    assert_secret_gone(&outcome, BACKGROUND_MEDIA);

    let heading = redacted(styled(TITLE, style()), &[TITLE]);
    assert!(heading.node(TITLE).get("style").is_none());
    assert_eq!(heading.plan.media, ids(&[BACKGROUND_MEDIA]));
}

#[test]
fn partly_redacted_nodes_keep_their_style() {
    let outcome = redacted(styled(INTRO, style()), &[PARAGRAPH]);

    assert_eq!(outcome.node(INTRO)["style"], style());
    assert!(outcome.plan.media.is_empty());
}

#[test]
fn whole_revisions_lose_the_background_of_the_root() {
    let source = styled(ARTICLE, json!({ "background": background() }));

    let outcome = redaction_of(source.clone(), &RedactionTargets::Everything).unwrap();

    assert_eq!(outcome.plan.media, ids(&[MEDIA, BACKGROUND_MEDIA]));
    assert_secret_gone(&outcome, BACKGROUND_MEDIA);

    let setup = Setup {
        retires_root_style: true,
        ..Setup::of_plan(outcome.plan, outcome.mapping, outcome.document)
    };
    for step in [DraftStep::ElementWise, DraftStep::Redaction] {
        let rewrite = setup.rewrite(&source, step);

        assert_eq!(rewrite.step, step);
        assert_eq!(rewrite.document, setup.head);
    }
}

#[test]
fn retired_nodes_in_drafts_take_the_style_of_the_head() {
    let setup = Setup::remapping(article(), &[INTRO]);
    let draft = styled(INTRO, style());

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    assert_eq!(rewrite.document, setup.head);
}

fn beside_a_kept_head(removed: &Value, published: &Value) -> Setup {
    let plan = RedactionPlan::new(&parse(removed.clone()), &RedactionTargets::Everything).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());
    let head = parse(remap_ids(published, &mapping));
    Setup {
        retires_root_style: true,
        ..Setup::of_plan(plan, mapping, head)
    }
}

#[test]
fn drafts_lose_the_root_style_of_a_revision_removed_beside_a_kept_head() {
    let mut removed = styled(ARTICLE, json!({ "background": background() }));
    removed["nodes"][ARTICLE]["note"] = json!(SECRET_NOTE);
    let published = styled(ARTICLE, json!({ "background": { "color": "#123456" } }));
    let setup = beside_a_kept_head(&removed, &published);

    for step in [DraftStep::ElementWise, DraftStep::Redaction] {
        let rewrite = setup.rewrite(&removed, step);

        assert_eq!(rewrite.step, step);
        let root = rewrite.document.node(id_of(ARTICLE)).unwrap();
        assert_eq!(root.style, None);
        assert!(root.extra.is_empty());
    }
}

#[test]
fn drafts_keep_the_root_style_they_share_with_a_kept_head_and_take_nothing_else() {
    let mut published = styled(ARTICLE, json!({ "background": { "color": "#123456" } }));
    published["kept"] = json!("shared");
    published["nodes"][ARTICLE]["kept"] = json!("shared");
    published["nodes"][ARTICLE]["only_in_head"] = json!("head");
    let mut removed = published.clone();
    removed["note"] = json!(SECRET_NOTE);
    removed["nodes"][ARTICLE]["note"] = json!(SECRET_NOTE);
    removed["nodes"][ARTICLE]
        .as_object_mut()
        .unwrap()
        .remove("only_in_head");
    let setup = beside_a_kept_head(&removed, &published);
    let bare = article();

    for step in [DraftStep::ElementWise, DraftStep::Redaction] {
        let rewrite = setup.rewrite(&removed, step);
        let root = rewrite.document.node(id_of(ARTICLE)).unwrap();
        let head_root = setup.head.node(id_of(ARTICLE)).unwrap();
        assert_eq!(root.style, head_root.style);
        assert_eq!(
            root.extra,
            json!({ "kept": "shared" }).as_object().unwrap().clone()
        );
        assert_eq!(
            rewrite.document.extra(),
            json!({ "kept": "shared" }).as_object().unwrap()
        );

        let rewrite = setup.rewrite(&bare, step);
        let root = rewrite.document.node(id_of(ARTICLE)).unwrap();
        assert_eq!(root.style, None, "{step:?}");
        assert!(root.extra.is_empty());
        assert!(rewrite.document.extra().is_empty());
    }
}

#[test]
fn retired_containers_in_drafts_keep_only_their_structure() {
    let own_text = id(0xa70);
    let with_group = |style: Value, note: &str| {
        let mut group = node_of_type("group");
        group["style"] = style;
        group["note"] = json!(note);
        let mut document = with_element(article(), TARGET, group);
        document["nodes"][HISTORY]["note"] = json!(note);
        document
    };
    let published = with_group(json!({ "radius": 4 }), "clean");
    let mut draft = with_group(json!({ "background": background() }), "secret note");
    draft["nodes"][TARGET]["children"] = json!([own_text]);
    draft["nodes"][&own_text] = paragraph_node(&id(0xa71), text_of("own text"));
    let setup = Setup::remapping(published.clone(), &[TARGET, HISTORY]);

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    let group = rewrite.document.node(setup.fresh(TARGET)).unwrap();
    assert_eq!(group.children(), [id_of(&own_text)]);
    for container in [TARGET, HISTORY] {
        let node = rewrite.document.node(setup.fresh(container)).unwrap();
        let head_node = setup.head.node(setup.fresh(container)).unwrap();
        assert_eq!(node.style, head_node.style, "{container}");
        assert_eq!(node.extra, head_node.extra, "{container}");
    }
}

#[test]
fn whole_revisions_lose_every_field_beside_the_removed_elements() {
    let source = article_with_wide_layout();
    let changes: [fn(&mut Value); 5] = [
        |document| document["nodes"][ARTICLE]["style"] = json!({ "background": background() }),
        |document| document["nodes"][ARTICLE]["note"] = json!(SECRET_NOTE),
        |document| document["nodes"][ARTICLE]["layouts"]["wide"]["note"] = json!(SECRET_NOTE),
        |document| document["note"] = json!(SECRET_NOTE),
        |document| document["nodes"][INTRO]["note"] = json!(SECRET_NOTE),
    ];
    for (position, change) in changes.into_iter().enumerate() {
        let mut changed = source.clone();
        change(&mut changed);
        let elements = [
            TITLE, PARAGRAPH, LIST, HISTORY, FIGURE, FACTS, SHAPE, BOOK, PAPER,
        ];
        let partly = redacted(changed.clone(), &elements).document;
        assert!(partly.holds_only_removed_elements(), "{position}");
        assert!(!partly.is_fully_removed(), "{position}");

        let outcome = redaction_of(changed.clone(), &RedactionTargets::Everything).unwrap();
        assert!(outcome.document.is_fully_removed(), "{position}");
        assert_secret_gone(&outcome, SECRET_NOTE);
        assert_eq!(outcome.plan.removes_root_style, position < 4, "{position}");

        let setup = Setup::of_plan(outcome.plan, outcome.mapping, outcome.document);
        for step in [DraftStep::ElementWise, DraftStep::Redaction] {
            assert_eq!(setup.rewrite(&changed, step).document, setup.head);
        }
    }
}

#[test]
fn drafts_without_retired_elements_lose_the_removed_root_style() {
    let mut source = styled(ARTICLE, json!({ "background": background() }));
    source["note"] = json!(SECRET_NOTE);
    source["nodes"][ARTICLE]["note"] = json!(SECRET_NOTE);
    let outcome = redaction_of(source.clone(), &RedactionTargets::Everything).unwrap();
    let setup = Setup {
        retires_root_style: true,
        ..Setup::of_plan(outcome.plan, outcome.mapping, outcome.document)
    };
    let own_heading = id(0xa80);
    let mut draft = source.clone();
    draft["nodes"] = json!({
        ARTICLE: source["nodes"][ARTICLE].clone(),
        &own_heading: heading("Own title")
    });
    draft["nodes"][ARTICLE]["children"] = json!([own_heading]);
    draft["sources"] = json!({});
    assert!(
        parse(draft.clone())
            .positional_ids()
            .is_disjoint(&setup.retired)
    );

    for step in [DraftStep::ElementWise, DraftStep::Redaction] {
        let rewrite = setup.rewrite(&draft, step);

        assert_eq!(rewrite.step, step);
        let json = serialized(&rewrite);
        assert!(json.contains("Own title"));
        assert!(!json.contains(SECRET_NOTE));
        assert!(!json.contains(BACKGROUND_MEDIA));
        assert!(rewrite.document.extra().is_empty());
    }
}

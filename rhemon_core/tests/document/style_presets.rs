// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    ComparisonLimits, Document, DocumentKind, DraftStep, ErrorCode, IdMapping, RedactionPlan,
    RedactionTargets, ValidationLevel, compare_documents,
    limits::{MAX_PRESET_NAME_LENGTH, MAX_STYLE_PRESETS},
    redact, remap_ids,
};
use serde_json::{Value, json};

use crate::{
    fixtures::*,
    redaction::{ids, redacted, redaction_of},
    redaction_drafts::Setup,
    remap::{fresh, id_of, mapping_of},
};

const PULL_QUOTE: &str = "00000000-0000-7000-8000-000000000e01";
const CARD: &str = "00000000-0000-7000-8000-000000000e02";
const OWN: &str = "00000000-0000-7000-8000-000000000e03";
const PRESET_SECRET: &str = "Quotes of J. Doe's diary";

fn pull_quote_style() -> Value {
    json!({
        "typography": { "font": "serif", "size": 28, "lineHeight": 1.3 },
        "border": { "color": "#1f4fd8", "width": 4 },
        "padding": 16
    })
}

fn card_style() -> Value {
    json!({
        "background": {
            "color": "#f4f4f4",
            "gradient": {
                "type": "linear",
                "angle": 90,
                "stops": [
                    { "color": "#ffffff", "position": 0 },
                    { "color": "#000000", "position": 1 }
                ]
            }
        },
        "radius": 8,
        "shadows": [{ "x": 0, "y": 2, "blur": 4, "color": "#00000033" }]
    })
}

fn preset_article() -> Value {
    let mut document = article();
    let nodes = &mut document["nodes"];
    nodes[ARTICLE]["stylePresets"] = json!([
        { "id": PULL_QUOTE, "name": PRESET_SECRET, "style": pull_quote_style() },
        { "id": CARD, "name": "Card", "style": card_style() }
    ]);
    nodes[INTRO]["style"] = pull_quote_style();
    nodes[INTRO]["stylePreset"] = json!(PULL_QUOTE);
    nodes[SHAPE]["stylePreset"] = json!(CARD);
    document
}

fn with_presets(presets: Value) -> Value {
    let mut document = article();
    document["nodes"][ARTICLE]["stylePresets"] = presets;
    document
}

fn preset(number: u32) -> Value {
    json!({ "id": id(0xe00 + number), "name": "Preset", "style": {} })
}

fn presets_of(document: &Value) -> &Value {
    &document["nodes"][ARTICLE]["stylePresets"]
}

#[test]
fn round_trips_presets_and_hints() {
    assert_eq!(round_trip(preset_article()), preset_article());
}

#[test]
fn canonicalizes_preset_styles_like_node_styles() {
    let verbose = with_presets(json!([{
        "id": PULL_QUOTE,
        "name": "Plain",
        "style": { "typography": {}, "radius": 0, "shadows": [] }
    }]));

    assert_eq!(
        presets_of(&round_trip(verbose)),
        &json!([{ "id": PULL_QUOTE, "name": "Plain", "style": {} }])
    );
    assert_eq!(round_trip(with_presets(json!([]))), article());
}

#[test]
fn accepts_presets_up_to_the_limit_on_both_roots() {
    let presets: Vec<Value> = (1..=u32::try_from(MAX_STYLE_PRESETS).unwrap())
        .map(preset)
        .collect();
    let longest = "n".repeat(MAX_PRESET_NAME_LENGTH);
    let mut profile = preset_article();
    profile["nodes"][ARTICLE]["type"] = json!("profile");

    parse(with_presets(json!(presets)));
    parse(with_presets(
        json!([{ "id": PULL_QUOTE, "name": longest, "style": {} }]),
    ));
    let document = Document::from_value_with(
        profile.clone(),
        DocumentKind::Profile,
        ValidationLevel::Draft,
    )
    .unwrap()
    .document;
    assert_eq!(serde_json::to_value(document).unwrap(), profile);
}

#[test]
fn rejects_invalid_presets() {
    let too_many: Vec<Value> = (1..=u32::try_from(MAX_STYLE_PRESETS + 1).unwrap())
        .map(preset)
        .collect();
    let too_long = "n".repeat(MAX_PRESET_NAME_LENGTH + 1);
    let named = |name: &str| json!([{ "id": PULL_QUOTE, "name": name, "style": {} }]);
    let styled = |style: Value| json!([{ "id": PULL_QUOTE, "name": "Preset", "style": style }]);
    let image = json!({ "background": { "image": { "media": MEDIA, "fit": "cover" } } });
    for (presets, code) in [
        (json!(too_many), ErrorCode::LimitExceeded),
        (json!({ "id": PULL_QUOTE }), ErrorCode::InvalidStyle),
        (json!([7]), ErrorCode::InvalidStyle),
        (
            json!([{ "name": "Preset", "style": {} }]),
            ErrorCode::InvalidStyle,
        ),
        (
            json!([{ "id": PULL_QUOTE, "style": {} }]),
            ErrorCode::InvalidStyle,
        ),
        (
            json!([{ "id": PULL_QUOTE, "name": "Preset" }]),
            ErrorCode::InvalidStyle,
        ),
        (
            json!([{ "id": "quote", "name": "Preset", "style": {} }]),
            ErrorCode::InvalidId,
        ),
        (named(" "), ErrorCode::InvalidStyle),
        (named("\u{200B}\u{3164}"), ErrorCode::InvalidStyle),
        (named("a\u{1b}"), ErrorCode::InvalidStyle),
        (named("a\u{202E}b"), ErrorCode::InvalidStyle),
        (named("a\u{2029}b"), ErrorCode::InvalidStyle),
        (named(&too_long), ErrorCode::LimitExceeded),
        (styled(json!("serif")), ErrorCode::InvalidStyle),
        (styled(image), ErrorCode::InvalidStyle),
        (
            styled(json!({ "typography": { "size": 1 } })),
            ErrorCode::InvalidStyle,
        ),
        (
            json!([{ "id": INTRO, "name": "Preset", "style": {} }]),
            ErrorCode::DuplicateId,
        ),
        (json!([preset(1), preset(1)]), ErrorCode::DuplicateId),
    ] {
        assert_rejected(with_presets(presets.clone()), code);
    }
    let mut shared = with_presets(json!([preset(1)]));
    shared["nodes"][ARTICLE]["palette"] = json!([{ "id": id(0xe01), "color": "#000000" }]);
    assert_rejected(shared, ErrorCode::DuplicateId);
}

#[test]
fn only_roots_hold_presets() {
    for node in [HISTORY, INTRO, SHAPE] {
        let mut document = article();
        document["nodes"][node]["stylePresets"] = json!([preset(1)]);

        assert_rejected(document, ErrorCode::InvalidStyle);
    }
}

#[test]
fn hints_must_name_a_preset_of_the_document() {
    let hinted = |node: &str, hint: Value| {
        let mut document = preset_article();
        document["nodes"][node]["stylePreset"] = hint;
        document
    };

    assert_rejected(hinted(FIGURE, json!(OWN)), ErrorCode::InvalidStyle);
    assert_rejected(hinted(FIGURE, json!(INTRO)), ErrorCode::InvalidStyle);
    assert_rejected(hinted(HISTORY, json!(CARD)), ErrorCode::InvalidStyle);
    assert_rejected(hinted(FIGURE, json!("card")), ErrorCode::InvalidId);
    parse(hinted(ARTICLE, json!(CARD)));
}

#[test]
fn unknown_preset_fields_are_accepted_only_from_the_base() {
    for path in [["stylePresets", "1"], ["stylePresets", "1/style"]] {
        let mut extended = preset_article();
        let pointer = format!("/nodes/{ARTICLE}/{}/{}", path[0], path[1]);
        extended.pointer_mut(&pointer).unwrap()["variant"] = json!("dark");

        assert_unknown_content_needs_base(extended, preset_article());
    }
}

#[test]
fn search_passages_never_contain_preset_names() {
    let passages = parse(preset_article()).text_passages();

    let mut plain = preset_article();
    plain["nodes"][ARTICLE]
        .as_object_mut()
        .unwrap()
        .remove("stylePresets");
    for node in [INTRO, SHAPE] {
        plain["nodes"][node]
            .as_object_mut()
            .unwrap()
            .remove("stylePreset");
    }
    assert_eq!(passages, parse(plain).text_passages());
}

#[test]
fn preset_ids_are_positional() {
    let positional = parse(preset_article()).positional_ids();

    assert!(positional.is_superset(&ids(&[PULL_QUOTE, CARD])));
}

#[test]
fn presets_and_hints_are_presentation_changes() {
    let from = preset_article();
    let mut to = from.clone();
    to["nodes"][ARTICLE]["stylePresets"][1]["style"]["radius"] = json!(12);
    to["nodes"][SHAPE]["stylePreset"] = json!(PULL_QUOTE);

    let comparison = compare_documents(
        Some(&parse(from)),
        &parse(to),
        ComparisonLimits {
            changes: usize::MAX,
            bytes: usize::MAX,
        },
    );

    let changes: BTreeSet<String> = comparison
        .changes
        .iter()
        .map(|change| change.id.to_string())
        .collect();
    assert_eq!(
        changes,
        BTreeSet::from([
            format!("node:{ARTICLE}:presentation"),
            format!("node:{SHAPE}:presentation")
        ])
    );
}

#[test]
fn remapping_renews_preset_ids_and_hints_together() {
    let mapping = mapping_of(&parse(preset_article()));

    let remapped = remap_ids(&preset_article(), &mapping);

    let nodes = &remapped["nodes"];
    let presets = &nodes[fresh(&mapping, ARTICLE)]["stylePresets"];
    assert_eq!(presets[0]["id"], fresh(&mapping, PULL_QUOTE));
    assert_eq!(
        nodes[fresh(&mapping, INTRO)]["stylePreset"],
        fresh(&mapping, PULL_QUOTE)
    );
    assert_eq!(
        nodes[fresh(&mapping, SHAPE)]["stylePreset"],
        fresh(&mapping, CARD)
    );
    parse(remapped);
}

#[test]
fn targeted_presets_are_removed_with_their_hints() {
    let outcome = redacted(preset_article(), &[PULL_QUOTE]);

    let mut expected = preset_article();
    expected["nodes"][ARTICLE]["stylePresets"]
        .as_array_mut()
        .unwrap()
        .remove(0);
    expected["nodes"][INTRO]
        .as_object_mut()
        .unwrap()
        .remove("stylePreset");
    assert_eq!(outcome.plan.retired, ids(&[PULL_QUOTE]));
    assert!(outcome.plan.contains_target);
    assert_eq!(outcome.value, expected);
    assert!(!outcome.value.to_string().contains(PRESET_SECRET));
}

#[test]
fn removing_everything_clears_presets_and_hints() {
    let source = preset_article();
    assert!(parse(source.clone()).holds_root_style());

    let outcome = redaction_of(source, &RedactionTargets::Everything).unwrap();

    assert!(outcome.plan.retired.is_superset(&ids(&[PULL_QUOTE, CARD])));
    assert!(outcome.plan.removes_root_style);
    assert!(!outcome.value.to_string().contains("stylePreset"));
    assert!(outcome.document.is_fully_removed());
}

#[test]
fn drafts_lose_retired_presets_and_their_hints() {
    let setup = Setup::redacting(preset_article(), &[PULL_QUOTE]);

    for step in [DraftStep::ElementWise, DraftStep::Redaction] {
        let rewrite = setup.rewrite(&preset_article(), step);

        assert_eq!(rewrite.step, step);
        assert_eq!(rewrite.document, setup.head);
        assert!(
            !rewrite
                .document
                .positional_ids()
                .contains(&id_of(PULL_QUOTE))
        );
    }
}

#[test]
fn drafts_take_retired_presets_from_a_remapped_head() {
    let mut clean = preset_article();
    clean["nodes"][ARTICLE]["stylePresets"][0]["name"] = json!("Pull quote");
    let setup = Setup::remapping(clean, &[PULL_QUOTE]);

    let rewrite = setup.rewrite(&preset_article(), DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    assert_eq!(rewrite.document, setup.head);
}

#[test]
fn drafts_keep_only_head_presets_when_everything_is_removed() {
    let document = parse(preset_article());
    let plan = RedactionPlan::new(&document, &RedactionTargets::Everything).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());
    let head = redact(&document, &RedactionTargets::Everything, &mapping).unwrap();
    let setup = Setup::of_plan(plan, mapping, head);
    let mut draft = preset_article();
    draft["nodes"][ARTICLE]["stylePresets"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": OWN, "name": "Own", "style": {} }));
    draft["nodes"][ARTICLE]["stylePreset"] = json!(OWN);

    for step in [DraftStep::ElementWise, DraftStep::Redaction] {
        let rewrite = setup.rewrite(&draft, step);

        let value = serde_json::to_value(&rewrite.document).unwrap();
        assert!(!value.to_string().contains("stylePreset"), "{step:?}");
    }
}

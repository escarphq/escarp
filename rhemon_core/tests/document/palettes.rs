// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    ChangeId, ComparisonLimits, Document, DocumentKind, DraftStep, ErrorCode, IdMapping,
    RedactionPlan, RedactionTargets, ValidationLevel, compare_documents,
    limits::{MAX_PALETTE_SWATCHES, MAX_SWATCH_NAME_LENGTH},
    redact, remap_ids, revert_changes,
};
use serde_json::{Value, json};

use crate::{
    fixtures::*,
    redaction::{ids, redacted, redaction_of},
    redaction_drafts::Setup,
    remap::{fresh, id_of, mapping_of},
};

const ACCENT: &str = "00000000-0000-7000-8000-000000000d01";
const INK: &str = "00000000-0000-7000-8000-000000000d02";
const OWN: &str = "00000000-0000-7000-8000-000000000d03";
const SWATCH_SECRET: &str = "Colour of J. Doe's car";

fn palette_article() -> Value {
    let mut document = article();
    document["nodes"][ARTICLE]["palette"] = json!([
        { "id": ACCENT, "color": "#1f4fd8", "name": SWATCH_SECRET },
        { "id": INK, "color": "#0b0d12cc" }
    ]);
    document
}

fn with_palette(palette: Value) -> Value {
    let mut document = article();
    document["nodes"][ARTICLE]["palette"] = palette;
    document
}

fn swatch(number: u32) -> Value {
    json!({ "id": id(0xd00 + number), "color": "#336699" })
}

fn palette_of(document: &Value) -> &Value {
    &document["nodes"][ARTICLE]["palette"]
}

#[test]
fn round_trips_palettes_in_user_order() {
    let reversed = with_palette(json!([
        { "id": INK, "color": "#0b0d12cc" },
        { "id": ACCENT, "color": "#0b0d12cc", "name": "Accent" }
    ]));

    assert_eq!(round_trip(palette_article()), palette_article());
    assert_eq!(round_trip(reversed.clone()), reversed);
}

#[test]
fn omits_empty_palettes() {
    assert_eq!(round_trip(with_palette(json!([]))), article());
}

#[test]
fn accepts_palettes_on_profile_roots() {
    let mut profile = palette_article();
    profile["nodes"][ARTICLE]["type"] = json!("profile");

    let document = Document::from_value_with(
        profile.clone(),
        DocumentKind::Profile,
        ValidationLevel::Publication,
    )
    .unwrap()
    .document;

    assert_eq!(serde_json::to_value(document).unwrap(), profile);
}

#[test]
fn accepts_palettes_up_to_the_limit() {
    let swatches: Vec<Value> = (1..=u32::try_from(MAX_PALETTE_SWATCHES).unwrap())
        .map(swatch)
        .collect();
    let longest = "n".repeat(MAX_SWATCH_NAME_LENGTH);
    let named = with_palette(json!([{ "id": ACCENT, "color": "#000000", "name": longest }]));

    parse(with_palette(json!(swatches)));
    parse(named);
}

#[test]
fn rejects_invalid_palettes() {
    let too_many: Vec<Value> = (1..=u32::try_from(MAX_PALETTE_SWATCHES + 1).unwrap())
        .map(swatch)
        .collect();
    let too_long = "n".repeat(MAX_SWATCH_NAME_LENGTH + 1);
    for (palette, code) in [
        (json!(too_many), ErrorCode::LimitExceeded),
        (json!({ "id": ACCENT }), ErrorCode::InvalidStyle),
        (json!([7]), ErrorCode::InvalidStyle),
        (
            json!([{ "id": ACCENT, "color": "blue" }]),
            ErrorCode::InvalidStyle,
        ),
        (json!([{ "id": ACCENT }]), ErrorCode::InvalidStyle),
        (json!([{ "color": "#000000" }]), ErrorCode::InvalidStyle),
        (
            json!([{ "id": "accent", "color": "#000000" }]),
            ErrorCode::InvalidId,
        ),
        (
            json!([{ "id": ACCENT, "color": "#000000", "name": " " }]),
            ErrorCode::InvalidStyle,
        ),
        (
            json!([{ "id": ACCENT, "color": "#000000", "name": "\u{200B}\u{2060}" }]),
            ErrorCode::InvalidStyle,
        ),
        (
            json!([{ "id": ACCENT, "color": "#000000", "name": "\u{FEFF}\u{3164}" }]),
            ErrorCode::InvalidStyle,
        ),
        (
            json!([{ "id": ACCENT, "color": "#000000", "name": "a\u{1b}" }]),
            ErrorCode::InvalidStyle,
        ),
        (
            json!([{ "id": ACCENT, "color": "#000000", "name": "a\u{202E}b" }]),
            ErrorCode::InvalidStyle,
        ),
        (
            json!([{ "id": ACCENT, "color": "#000000", "name": "a\u{2067}b" }]),
            ErrorCode::InvalidStyle,
        ),
        (
            json!([{ "id": ACCENT, "color": "#000000", "name": "a\u{2028}b" }]),
            ErrorCode::InvalidStyle,
        ),
        (
            json!([{ "id": ACCENT, "color": "#000000", "name": too_long }]),
            ErrorCode::LimitExceeded,
        ),
        (
            json!([{ "id": INTRO, "color": "#000000" }]),
            ErrorCode::DuplicateId,
        ),
        (
            json!([{ "id": BOOK, "color": "#000000" }]),
            ErrorCode::DuplicateId,
        ),
        (json!([swatch(1), swatch(1)]), ErrorCode::DuplicateId),
    ] {
        assert_rejected(with_palette(palette.clone()), code);
    }
}

#[test]
fn only_roots_hold_palettes() {
    for node in [HISTORY, INTRO, SHAPE] {
        let mut document = article();
        document["nodes"][node]["palette"] = json!([swatch(1)]);

        assert_rejected(document, ErrorCode::InvalidStyle);
    }
}

#[test]
fn unknown_swatch_fields_are_accepted_only_from_the_base() {
    let mut extended = palette_article();
    extended["nodes"][ARTICLE]["palette"][1]["token"] = json!("ink");

    assert_unknown_content_needs_base(extended, palette_article());
}

#[test]
fn search_passages_never_contain_swatch_names() {
    let passages = parse(palette_article()).text_passages();

    assert_eq!(passages, parse(article()).text_passages());
}

#[test]
fn swatch_ids_are_positional() {
    let positional = parse(palette_article()).positional_ids();

    assert!(positional.is_superset(&ids(&[ACCENT, INK])));
}

#[test]
fn palette_changes_are_presentation_changes_of_the_root() {
    let from = palette_article();
    let mut to = from.clone();
    to["nodes"][ARTICLE]["palette"][0]["color"] = json!("#d81f4f");
    let mut head = to.clone();
    head["nodes"][TITLE] = heading("Rhemon project");
    let change = format!("node:{ARTICLE}:presentation");
    let selected: BTreeSet<ChangeId> = [change.parse().unwrap()].into();

    let comparison = compare_documents(
        Some(&parse(from.clone())),
        &parse(to.clone()),
        ComparisonLimits {
            changes: usize::MAX,
            bytes: usize::MAX,
        },
    );
    let revert = revert_changes(
        &parse(head.clone()),
        &parse(from),
        &parse(to),
        Some(&selected),
    )
    .unwrap();

    let changes: Vec<String> = comparison
        .changes
        .iter()
        .map(|change| change.id.to_string())
        .collect();
    assert_eq!(changes, [change]);
    let mut expected = head;
    expected["nodes"][ARTICLE]["palette"][0]["color"] = json!("#1f4fd8");
    assert_eq!(
        serde_json::to_value(revert.document.unwrap()).unwrap(),
        expected
    );
}

#[test]
fn remapping_renews_swatch_ids() {
    let mapping = mapping_of(&parse(palette_article()));

    let remapped = remap_ids(&palette_article(), &mapping);

    let palette = &remapped["nodes"][fresh(&mapping, ARTICLE)]["palette"];
    assert_eq!(palette[0]["id"], fresh(&mapping, ACCENT));
    assert_eq!(palette[1]["id"], fresh(&mapping, INK));
    parse(remapped);
}

#[test]
fn targeted_swatches_are_removed_and_retired() {
    let outcome = redacted(palette_article(), &[ACCENT]);

    assert_eq!(outcome.plan.retired, ids(&[ACCENT]));
    assert!(outcome.plan.contains_target);
    assert_eq!(
        palette_of(&outcome.value),
        &json!([{ "id": INK, "color": "#0b0d12cc" }])
    );
    assert!(!outcome.value.to_string().contains(SWATCH_SECRET));
    assert!(!outcome.document.positional_ids().contains(&id_of(ACCENT)));
}

#[test]
fn removing_everything_clears_the_palette() {
    let source = palette_article();
    assert!(parse(source.clone()).holds_root_style());

    let outcome = redaction_of(source, &RedactionTargets::Everything).unwrap();

    assert!(outcome.plan.retired.is_superset(&ids(&[ACCENT, INK])));
    assert!(outcome.plan.removes_root_style);
    assert!(palette_of(&outcome.value).is_null());
    assert!(outcome.document.is_fully_removed());
}

#[test]
fn drafts_lose_retired_swatches() {
    let setup = Setup::redacting(palette_article(), &[ACCENT]);

    for step in [DraftStep::ElementWise, DraftStep::Redaction] {
        let rewrite = setup.rewrite(&palette_article(), step);

        assert_eq!(rewrite.step, step);
        assert_eq!(rewrite.document, setup.head);
        assert!(
            rewrite
                .document
                .positional_ids()
                .is_disjoint(&setup.retired)
        );
    }
}

#[test]
fn drafts_take_retired_swatches_from_a_remapped_head() {
    let mut clean = palette_article();
    clean["nodes"][ARTICLE]["palette"][0]["name"] = json!("Accent");
    let setup = Setup::remapping(clean, &[ACCENT]);

    let rewrite = setup.rewrite(&palette_article(), DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    assert_eq!(rewrite.document, setup.head);
}

#[test]
fn drafts_keep_only_head_swatches_when_everything_is_removed() {
    let document = parse(palette_article());
    let plan = RedactionPlan::new(&document, &RedactionTargets::Everything).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());
    let head = redact(&document, &RedactionTargets::Everything, &mapping).unwrap();
    let setup = Setup::of_plan(plan, mapping, head);
    let mut draft = palette_article();
    draft["nodes"][ARTICLE]["palette"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": OWN, "color": "#ffffff", "name": "Own" }));

    for step in [DraftStep::ElementWise, DraftStep::Redaction] {
        let rewrite = setup.rewrite(&draft, step);

        let value = serde_json::to_value(&rewrite.document).unwrap();
        assert!(palette_of(&value).is_null(), "{step:?}");
    }
}

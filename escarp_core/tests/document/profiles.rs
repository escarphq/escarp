// SPDX-License-Identifier: AGPL-3.0-only

use escarp_core::document::{
    Document, DocumentError, DocumentKind, ErrorCode, PassageRole, ValidatedDocument,
    ValidationLevel,
};
use serde_json::{Value, json};

use crate::fixtures::*;

fn with_profile_root(mut document: Value) -> Value {
    document["nodes"][ARTICLE]["type"] = json!("profile");
    document
}

fn validate(
    value: Value,
    kind: DocumentKind,
    level: ValidationLevel,
) -> Result<ValidatedDocument, DocumentError> {
    Document::from_value_with(value, kind, level)
}

fn parse_profile(value: Value) -> Document {
    validate(value, DocumentKind::Profile, ValidationLevel::Publication)
        .unwrap()
        .document
}

fn profile_rejection(value: Value) -> DocumentError {
    validate(value, DocumentKind::Profile, ValidationLevel::Publication).unwrap_err()
}

#[test]
fn profiles_accept_the_same_content_and_layouts_as_articles() {
    let source = with_profile_root(article_with_wide_layout());

    let document = parse_profile(source.clone());

    assert_eq!(document.title_text(), "Escarp");
    assert_eq!(document.text_passages()[0].role, PassageRole::Title);
    assert_eq!(
        document.text_passages(),
        parse(article_with_wide_layout()).text_passages()
    );
    assert_eq!(
        document.cited_sources(),
        parse(article_with_wide_layout()).cited_sources()
    );
    let serialized = serde_json::to_value(&document).unwrap();
    assert_eq!(serialized["nodes"][ARTICLE], source["nodes"][ARTICLE]);
    assert_eq!(parse_profile(serialized), document);
}

#[test]
fn documents_of_the_other_kind_are_rejected_at_every_level() {
    for level in [ValidationLevel::Publication, ValidationLevel::Draft] {
        for (document, kind) in [
            (article(), DocumentKind::Profile),
            (with_profile_root(article()), DocumentKind::Article),
        ] {
            let error = validate(document, kind, level).unwrap_err();

            assert_eq!(error.code(), ErrorCode::InvalidRoot);
            assert_eq!(error.location().unwrap().to_string(), ARTICLE);
        }
    }
}

#[test]
fn parsing_without_a_kind_rejects_profiles() {
    assert_eq!(
        rejection(with_profile_root(article())),
        ErrorCode::InvalidRoot
    );
}

#[test]
fn root_types_are_rejected_below_the_root() {
    for root_type in ["article", "profile"] {
        let mut document = article();
        document["nodes"][&id(100)] = json!({ "type": root_type, "children": [id(101)] });
        document["nodes"][&id(101)] = heading("Nested");
        document["nodes"][HISTORY]["children"] = json!([HISTORY_HEADING, HISTORY_TEXT, id(100)]);

        assert_eq!(rejection(document.clone()), ErrorCode::InvalidRoot);
        let error = profile_rejection(with_profile_root(document));
        assert_eq!(error.code(), ErrorCode::InvalidRoot);
        assert_eq!(error.location().unwrap().to_string(), id(100));
    }
}

#[test]
fn profiles_need_a_title_heading() {
    let mut document = with_profile_root(article());
    document["nodes"][ARTICLE]["children"] = json!([INTRO, TITLE, HISTORY, FIGURE, FACTS, SHAPE]);

    assert_eq!(
        profile_rejection(document).code(),
        ErrorCode::HeadingRequired
    );
}

#[test]
fn profiles_need_frames_for_their_free_layouts() {
    let mut document = with_profile_root(article_with_wide_layout());
    document["nodes"][INTRO]
        .as_object_mut()
        .unwrap()
        .remove("frames");

    let error = profile_rejection(document);

    assert_eq!(error.code(), ErrorCode::MissingFrame);
    assert_eq!(error.location().unwrap().to_string(), INTRO);
}

#[test]
fn profiles_share_the_layout_rules_of_articles() {
    let auto = json!({
        "wide": { "mode": "auto", "direction": "row", "gap": 0, "padding": 0, "align": "start" }
    });
    let narrow = json!({ "wide": { "mode": "free", "width": 100, "height": 600 } });

    for layouts in [auto, narrow] {
        let mut document = article();
        document["nodes"][ARTICLE]["layouts"] = layouts;

        assert_eq!(rejection(document.clone()), ErrorCode::InvalidLayout);
        assert_eq!(
            profile_rejection(with_profile_root(document)).code(),
            ErrorCode::InvalidLayout
        );
    }
}

#[test]
fn profile_drafts_report_the_same_diagnostics_as_article_drafts() {
    let mut document = article();
    document["nodes"][TITLE] = heading(" ");
    document["nodes"][FIGURE]["alt"] = json!("");

    let article = validate(
        document.clone(),
        DocumentKind::Article,
        ValidationLevel::Draft,
    )
    .unwrap();
    let profile = validate(
        with_profile_root(document),
        DocumentKind::Profile,
        ValidationLevel::Draft,
    )
    .unwrap();

    assert_eq!(profile.diagnostics.len(), 2);
    assert_eq!(profile.diagnostics, article.diagnostics);
}

#[test]
fn profiles_keep_unknown_content_only_from_their_base() {
    let mut document = with_profile_root(article_with_wide_layout());
    document["nodes"][ARTICLE]["layouts"]["wide"]["theme"] = json!("slate");
    let base = parse_profile(document.clone());
    document["nodes"][ARTICLE]["layouts"]["wide"]["theme"] = json!("basalt");
    let changed = parse_profile(document);

    assert!(base.check_unknown_content(Some(&base)).is_ok());
    for (document, base) in [(&base, None), (&changed, Some(&base))] {
        let error = document.check_unknown_content(base).unwrap_err();

        assert_eq!(error.code(), ErrorCode::UnknownContent);
        assert_eq!(error.location().unwrap().to_string(), ARTICLE);
    }
}

// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    Document, DocumentKind, DraftRewrite, DraftRewriteContext, DraftStep, Id, IdMapping,
    RedactionPlan, RedactionTargets, ValidationLevel, redact, remap_ids, rewrite_draft,
};
use serde_json::{Value, json};

use crate::{fixtures::*, remap::id_of};

const SECRET: &str = "secret in the draft";
const OWN_EDIT: &str = "an edit of the draft owner";
const NEW_PARAGRAPH: &str = "00000000-0000-7000-8000-000000000a01";
const NEW_BLOCK: &str = "00000000-0000-7000-8000-000000000a02";

pub struct Setup {
    pub retired: BTreeSet<Id>,
    pub unnamed: BTreeSet<Id>,
    pub mapping: IdMapping,
    pub head: Document,
    pub retires_root_style: bool,
    pub attached_connectors: BTreeSet<Id>,
    pub connected_ends: BTreeSet<Id>,
}

impl Setup {
    pub fn of_plan(plan: RedactionPlan, mapping: IdMapping, head: Document) -> Self {
        Self {
            retired: plan.retired,
            unnamed: plan.unnamed,
            mapping,
            head,
            retires_root_style: plan.removes_root_style,
            attached_connectors: plan.attached_connectors,
            connected_ends: plan.connected_ends,
        }
    }

    pub fn redacting(published: Value, ids: &[&str]) -> Self {
        let document = parse(published);
        let targets = RedactionTargets::Elements(ids.iter().map(|id| id_of(id)).collect());
        let plan = RedactionPlan::new(&document, &targets).unwrap();
        let mapping = IdMapping::fresh_for(plan.retired.iter().copied());
        let head = redact(&document, &targets, &mapping).unwrap();
        Self::of_plan(plan, mapping, head)
    }

    pub fn remapping(published: Value, ids: &[&str]) -> Self {
        Self::beside(&published, &published, ids)
    }

    pub fn beside(removed: &Value, published: &Value, ids: &[&str]) -> Self {
        let targets = RedactionTargets::Elements(ids.iter().map(|id| id_of(id)).collect());
        let plan = RedactionPlan::new(&parse(removed.clone()), &targets).unwrap();
        let mapping = IdMapping::fresh_for(plan.retired.iter().copied());
        let head = parse(remap_ids(published, &mapping));
        Self::of_plan(plan, mapping, head)
    }

    pub fn rewrite(&self, draft: &Value, first_step: DraftStep) -> DraftRewrite {
        let context = DraftRewriteContext {
            head: &self.head,
            retired: &self.retired,
            mapping: &self.mapping,
            retires_root_style: self.retires_root_style,
            attached_connectors: &self.attached_connectors,
            connected_ends: &self.connected_ends,
            unnamed: &self.unnamed,
            clears_all_names: false,
        };
        rewrite_draft(draft, &context, first_step)
    }

    pub fn fresh(&self, original: &str) -> Id {
        self.mapping.get(id_of(original)).unwrap()
    }
}

pub fn serialized(rewrite: &DraftRewrite) -> String {
    serde_json::to_string(&rewrite.document).unwrap()
}

fn draft_with_edits() -> Value {
    let mut draft = article();
    draft["nodes"][HISTORY_TEXT]["blocks"][0]["content"] = text_of(SECRET);
    draft["nodes"][INTRO]["blocks"][0]["content"] = text_of(OWN_EDIT);
    draft
}

#[test]
fn a_retired_paragraph_takes_the_content_of_the_head_and_other_edits_stay() {
    let setup = Setup::redacting(article(), &[HISTORY_PARAGRAPH]);

    let rewrite = setup.rewrite(&draft_with_edits(), DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    let json = serialized(&rewrite);
    assert!(!json.contains(SECRET));
    assert!(json.contains(OWN_EDIT));
    assert!(
        rewrite
            .marker_owners
            .contains(&setup.fresh(HISTORY_PARAGRAPH))
    );
    assert!(
        rewrite
            .document
            .positional_ids()
            .is_disjoint(&setup.retired)
    );
}

#[test]
fn a_draft_equal_to_the_published_state_ends_up_equal_to_the_head() {
    let setup = Setup::redacting(article(), &[HISTORY]);

    let rewrite = setup.rewrite(&article(), DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    assert_eq!(rewrite.document, setup.head);
}

#[test]
fn a_draft_without_retired_ids_is_only_remapped() {
    let setup = Setup::redacting(article(), &[HISTORY_PARAGRAPH]);
    let mut draft = article();
    draft["nodes"][HISTORY_TEXT]["blocks"] = json!([{
        "type": "paragraph",
        "id": NEW_BLOCK,
        "content": text_of(OWN_EDIT)
    }]);

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    assert!(serialized(&rewrite).contains(OWN_EDIT));
}

#[test]
fn text_moved_out_of_a_removed_section_does_not_survive_under_its_new_id() {
    let setup = Setup::redacting(article(), &[HISTORY]);
    let mut draft = draft_with_edits();
    let moved = draft["nodes"][HISTORY_TEXT]["blocks"][0].clone();
    draft["nodes"][INTRO]["blocks"]
        .as_array_mut()
        .unwrap()
        .push(moved);
    draft["nodes"][HISTORY_TEXT]["blocks"] = json!([{
        "type": "paragraph",
        "id": NEW_BLOCK,
        "content": text_of("replacement")
    }]);

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    let json = serialized(&rewrite);
    assert!(!json.contains(SECRET));
    assert!(json.contains(OWN_EDIT));
    assert!(rewrite.marker_owners.contains(&setup.fresh(HISTORY)));
    assert!(
        rewrite
            .marker_owners
            .contains(&setup.fresh(HISTORY_PARAGRAPH))
    );
}

#[test]
fn elements_the_head_lacks_get_markers_and_new_elements_stay() {
    let setup = Setup::redacting(article(), &[HISTORY]);
    let mut draft = article();
    draft["nodes"][HISTORY_TEXT]["blocks"][0]["content"] = text_of(SECRET);
    draft["nodes"][id(0xa10)] = paragraph_node(NEW_PARAGRAPH, text_of("new text"));
    draft["nodes"][ARTICLE]["children"] =
        json!([TITLE, INTRO, HISTORY, FIGURE, FACTS, SHAPE, id(0xa10)]);

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    let json = serialized(&rewrite);
    assert!(!json.contains(SECRET));
    assert!(json.contains("new text"));
    assert_eq!(rewrite.step, DraftStep::ElementWise);
}

#[test]
fn retired_sources_take_the_head_state() {
    let setup = Setup::redacting(article(), &[BOOK]);

    let rewrite = setup.rewrite(&article(), DraftStep::ElementWise);

    assert!(
        rewrite.document.sources()[&setup.fresh(BOOK)].is_redacted(),
        "the source is redacted"
    );
    assert!(rewrite.marker_owners.contains(&setup.fresh(BOOK)));
}

#[test]
fn retired_citations_become_redaction_inlines() {
    let setup = Setup::redacting(article(), &[CITATION]);

    let rewrite = setup.rewrite(&article(), DraftStep::ElementWise);

    assert_eq!(rewrite.document, setup.head);
}

#[test]
fn retired_list_items_and_fact_entries_take_the_head_content() {
    let setup = Setup::redacting(article(), &[LIST_ITEM, FACT_ENTRY]);
    let mut draft = article();
    draft["nodes"][INTRO]["blocks"][1]["items"][0]["content"] = text_of(SECRET);
    draft["nodes"][FACTS]["entries"][0]["value"] = text_of(SECRET);

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert!(!serialized(&rewrite).contains(SECRET));
    assert_eq!(rewrite.document, setup.head);
}

#[test]
fn nodes_the_head_holds_only_remapped_take_its_content() {
    let setup = Setup::remapping(article(), &[HISTORY_TEXT]);
    let mut draft = article();
    draft["nodes"][HISTORY_TEXT]["blocks"][0]["content"] = text_of(OWN_EDIT);

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    assert!(!serialized(&rewrite).contains(OWN_EDIT));
    assert_eq!(rewrite.document, setup.head);
}

#[test]
fn a_block_moved_out_of_a_node_the_head_still_holds_falls_back_to_redaction() {
    let setup = Setup::remapping(article(), &[HISTORY_TEXT]);
    let mut draft = draft_with_edits();
    let moved = draft["nodes"][HISTORY_TEXT]["blocks"][0].clone();
    draft["nodes"][INTRO]["blocks"]
        .as_array_mut()
        .unwrap()
        .push(moved);
    draft["nodes"][HISTORY_TEXT]["blocks"] = json!([{
        "type": "paragraph",
        "id": NEW_BLOCK,
        "content": text_of("replacement")
    }]);

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::Redaction);
    let json = serialized(&rewrite);
    assert!(!json.contains(SECRET));
    assert!(json.contains(OWN_EDIT));
    assert!(rewrite.marker_owners.contains(&setup.fresh(HISTORY_TEXT)));
}

#[test]
fn the_redaction_step_can_be_requested_directly() {
    let setup = Setup::redacting(article(), &[HISTORY_PARAGRAPH]);

    let rewrite = setup.rewrite(&draft_with_edits(), DraftStep::Redaction);

    assert_eq!(rewrite.step, DraftStep::Redaction);
    let json = serialized(&rewrite);
    assert!(!json.contains(SECRET));
    assert!(json.contains(OWN_EDIT));
    assert!(
        rewrite
            .document
            .positional_ids()
            .is_disjoint(&setup.retired)
    );
}

#[test]
fn the_head_replacement_can_be_requested_directly() {
    let setup = Setup::redacting(article(), &[HISTORY_PARAGRAPH]);

    let rewrite = setup.rewrite(&draft_with_edits(), DraftStep::HeadReplacement);

    assert_eq!(rewrite.step, DraftStep::HeadReplacement);
    assert_eq!(rewrite.document, setup.head);
    assert_eq!(rewrite.marker_owners, setup.head.marker_owners());
}

#[test]
fn drafts_the_core_cannot_parse_are_replaced_by_the_head() {
    let setup = Setup::redacting(article(), &[HISTORY_PARAGRAPH]);
    let mut draft = draft_with_edits();
    draft["schema"] = json!(99);

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::HeadReplacement);
    assert_eq!(rewrite.document, setup.head);
}

#[test]
fn incomplete_drafts_are_rewritten_at_draft_level() {
    let setup = Setup::redacting(article(), &[HISTORY_PARAGRAPH]);
    let mut draft = draft_with_edits();
    draft["nodes"][FIGURE]["alt"] = json!("");
    draft["nodes"][INTRO]["blocks"][0]["content"] =
        json!([{ "type": "citation", "id": CITATION, "sources": [id(0xa20)] }]);
    draft["nodes"][TITLE]["content"] = text_of(" ");

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    assert!(!serialized(&rewrite).contains(SECRET));
    assert!(
        Document::from_value_with(
            serde_json::to_value(&rewrite.document).unwrap(),
            DocumentKind::Article,
            ValidationLevel::Draft,
        )
        .is_ok()
    );
}

#[test]
fn incomplete_drafts_survive_the_redaction_step() {
    let setup = Setup::redacting(article(), &[HISTORY_PARAGRAPH]);
    let mut draft = draft_with_edits();
    draft["nodes"][FIGURE]["alt"] = json!("");

    let rewrite = setup.rewrite(&draft, DraftStep::Redaction);

    assert_eq!(rewrite.step, DraftStep::Redaction);
    assert!(!serialized(&rewrite).contains(SECRET));
}

#[test]
fn profile_drafts_are_rewritten_as_profiles() {
    let mut profile = article();
    profile["nodes"][ARTICLE]["type"] = json!("profile");
    let published = Document::from_value_with(
        profile.clone(),
        DocumentKind::Profile,
        ValidationLevel::Publication,
    )
    .unwrap()
    .document;
    let targets = RedactionTargets::Elements(BTreeSet::from([id_of(HISTORY_PARAGRAPH)]));
    let plan = RedactionPlan::new(&published, &targets).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());
    let head = redact(&published, &targets, &mapping).unwrap();
    let context = DraftRewriteContext {
        head: &head,
        retired: &plan.retired,
        mapping: &mapping,
        retires_root_style: false,
        attached_connectors: &plan.attached_connectors,
        connected_ends: &plan.connected_ends,
        unnamed: &plan.unnamed,
        clears_all_names: false,
    };
    let mut draft = profile;
    draft["nodes"][HISTORY_TEXT]["blocks"][0]["content"] = text_of(SECRET);

    for step in [DraftStep::ElementWise, DraftStep::Redaction] {
        let rewrite = rewrite_draft(&draft, &context, step);

        assert_eq!(rewrite.step, step);
        assert_eq!(rewrite.document.kind(), DocumentKind::Profile);
        assert!(!serialized(&rewrite).contains(SECRET));
    }
}

#[test]
fn whole_revision_redactions_rewrite_drafts_to_markers() {
    let document = parse(article_with_wide_layout());
    let plan = RedactionPlan::new(&document, &RedactionTargets::Everything).unwrap();
    let mapping = IdMapping::fresh_for(plan.retired.iter().copied());
    let head = redact(&document, &RedactionTargets::Everything, &mapping).unwrap();
    let context = DraftRewriteContext {
        head: &head,
        retired: &plan.retired,
        mapping: &mapping,
        retires_root_style: true,
        attached_connectors: &plan.attached_connectors,
        connected_ends: &plan.connected_ends,
        unnamed: &plan.unnamed,
        clears_all_names: false,
    };
    let mut draft = article_with_wide_layout();
    draft["nodes"][INTRO]["blocks"][0]["content"] = text_of(SECRET);

    for step in [DraftStep::ElementWise, DraftStep::Redaction] {
        let rewrite = rewrite_draft(&draft, &context, step);

        assert_eq!(rewrite.step, step);
        assert!(!serialized(&rewrite).contains(SECRET));
        assert!(rewrite.document.positional_ids().is_disjoint(&plan.retired));
    }
}

#[test]
fn element_wise_rewrites_drop_locators_of_fully_redacted_citations() {
    let mut published = article();
    published["nodes"][HISTORY_TEXT]["blocks"][0]["content"][1]["sources"] = json!([BOOK]);
    published["nodes"][HISTORY_TEXT]["blocks"][0]["content"][1]["locator"] =
        json!("LOCATOR-SECRET");
    let setup = Setup::redacting(published.clone(), &[BOOK]);

    let rewrite = setup.rewrite(&published, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    assert!(!serialized(&rewrite).contains("LOCATOR-SECRET"));
}

#[test]
fn retired_nodes_take_the_unknown_presentation_fields_of_the_head() {
    const GROUP: &str = "00000000-0000-7000-8000-000000000a03";
    const GROUP_SHAPE: &str = "00000000-0000-7000-8000-000000000a04";
    let mut clean = with_element(
        article(),
        GROUP,
        json!({
            "type": "group",
            "children": [GROUP_SHAPE],
            "layouts": { "wide": { "mode": "free", "width": 400, "height": 200 } }
        }),
    );
    clean["nodes"][GROUP_SHAPE] = json!({
        "type": "shape",
        "shape": "ellipse",
        "fill": "#ff9900",
        "frames": { "wide": { "x": 0, "y": 0, "width": 100, "height": 40, "z": 0 } }
    });
    let mut draft = clean.clone();
    draft["nodes"][GROUP]["layouts"]["wide"]["note"] = json!(SECRET);
    draft["nodes"][GROUP_SHAPE]["frames"]["wide"]["note"] = json!(SECRET);
    let setup = Setup::remapping(clean, &[GROUP]);

    let rewrite = setup.rewrite(&draft, DraftStep::ElementWise);

    assert_eq!(rewrite.step, DraftStep::ElementWise);
    assert_eq!(rewrite.document, setup.head);
    assert!(!serialized(&rewrite).contains(SECRET));
}

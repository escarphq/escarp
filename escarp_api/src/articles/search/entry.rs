// SPDX-License-Identifier: AGPL-3.0-only

use escarp_core::document::{Document, PassageRole, TextPassage};

use super::terms::{title_key, title_text, tokenize};

const MAX_TITLE_CHARACTERS: usize = 300;
const MAX_BODY_TEXT_BYTES: usize = 64 * 1024;
const MAX_TERM_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SearchEntry {
    pub(super) title_text: String,
    pub(super) title_key: String,
    pub(super) title_terms: String,
    pub(super) heading_terms: String,
    pub(super) body_terms: String,
    pub(super) alternative_terms: String,
    pub(super) body_text: String,
}

impl SearchEntry {
    pub(super) fn from_document(document: &Document) -> Self {
        let title = document.title_text();
        let passages = document.text_passages();
        let mut remaining_bytes = MAX_TERM_BYTES;
        let mut terms = |role| join_terms(&passages, role, &mut remaining_bytes);

        Self {
            title_text: truncate_title(&title_text(&title)),
            title_key: truncate_title(&title_key(&title)),
            title_terms: terms(PassageRole::Title),
            heading_terms: terms(PassageRole::Heading),
            body_terms: terms(PassageRole::Body),
            alternative_terms: terms(PassageRole::AlternativeText),
            body_text: body_text(&passages),
        }
    }
}

fn truncate_title(title: &str) -> String {
    title.chars().take(MAX_TITLE_CHARACTERS).collect()
}

fn join_terms(passages: &[TextPassage], role: PassageRole, remaining_bytes: &mut usize) -> String {
    let mut terms = String::new();
    for token in passages
        .iter()
        .filter(|passage| passage.role == role)
        .flat_map(|passage| tokenize(&passage.text))
    {
        let Some(remaining) = remaining_bytes.checked_sub(token.term.len() + 1) else {
            break;
        };
        *remaining_bytes = remaining;
        if !terms.is_empty() {
            terms.push(' ');
        }
        terms.push_str(&token.term);
    }
    terms
}

fn body_text(passages: &[TextPassage]) -> String {
    let words = passages
        .iter()
        .filter(|passage| passage.role == PassageRole::Body)
        .flat_map(|passage| passage.text.split_whitespace());
    let mut text = String::new();
    for word in words {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(word);
        if text.len() > MAX_BODY_TEXT_BYTES {
            text.truncate(text.floor_char_boundary(MAX_BODY_TEXT_BYTES));
            break;
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passage(role: PassageRole, text: &str) -> TextPassage {
        TextPassage {
            role,
            text: text.to_owned(),
        }
    }

    #[test]
    fn joins_folded_terms_of_one_role() {
        let passages = [
            passage(PassageRole::Heading, "Über Granit!"),
            passage(PassageRole::Body, "hidden"),
            passage(PassageRole::Heading, "東京都"),
        ];

        assert_eq!(
            join_terms(&passages, PassageRole::Heading, &mut 1_000),
            "uber granit 東京 京都 都"
        );
    }

    #[test]
    fn bounds_the_terms_of_all_roles_together() {
        let passages = [
            passage(PassageRole::Title, "one two"),
            passage(PassageRole::Body, "three four five"),
        ];
        let mut remaining = 14;

        assert_eq!(
            join_terms(&passages, PassageRole::Title, &mut remaining),
            "one two"
        );
        assert_eq!(
            join_terms(&passages, PassageRole::Body, &mut remaining),
            "three"
        );
        assert_eq!(remaining, 0);
    }

    #[test]
    fn joins_and_bounds_the_body_text() {
        assert_eq!(
            body_text(&[
                passage(PassageRole::Title, "Title"),
                passage(PassageRole::Body, " First \u{a0} paragraph. "),
                passage(PassageRole::AlternativeText, "Hidden"),
                passage(PassageRole::Body, "Second."),
            ]),
            "First paragraph. Second."
        );

        let long = body_text(&[passage(
            PassageRole::Body,
            &format!("a{}", "ä".repeat(MAX_BODY_TEXT_BYTES)),
        )]);
        assert_eq!(long.len(), MAX_BODY_TEXT_BYTES - 1);
    }
}

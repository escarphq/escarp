// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::Document;
use uuid::Uuid;

const MAX_SLUG_LENGTH: usize = 100;
const MAX_TITLE_LENGTH: usize = 300;
const MAX_SUMMARY_LENGTH: usize = 500;
const NEUTRAL_SLUG_PREFIX: &str = "removed-";
const NEUTRAL_SLUG_DIGITS: [usize; 2] = [12, 24];
pub(crate) const NEUTRAL_ADDRESS_REASON: &str = "Removed for legal reasons";
pub(crate) const NEUTRAL_SLUG_PATTERN: &str = "^removed-([0-9a-f]{12}|[0-9a-f]{24})$";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleSlug(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ArticleSlugError {
    #[error("slug must be between 1 and 100 characters long")]
    InvalidLength,
    #[error("slug may only contain lowercase letters and digits separated by single hyphens")]
    InvalidFormat,
    #[error("slug must not be an article identifier")]
    ResemblesIdentifier,
    #[error("slug is reserved for removed addresses")]
    Reserved,
}

impl ArticleSlug {
    pub fn parse(input: &str) -> Result<Self, ArticleSlugError> {
        if input.is_empty() {
            return Err(ArticleSlugError::InvalidLength);
        }
        let valid_format = input.split('-').all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        });
        if !valid_format {
            return Err(ArticleSlugError::InvalidFormat);
        }
        if input.len() > MAX_SLUG_LENGTH {
            return Err(ArticleSlugError::InvalidLength);
        }
        if Uuid::try_parse(input).is_ok() {
            return Err(ArticleSlugError::ResemblesIdentifier);
        }
        Ok(Self(input.to_owned()))
    }

    pub fn parse_for_claim(input: &str) -> Result<Self, ArticleSlugError> {
        let slug = Self::parse(input)?;
        let is_reserved = input
            .strip_prefix(NEUTRAL_SLUG_PREFIX)
            .is_some_and(|digits| {
                NEUTRAL_SLUG_DIGITS.contains(&digits.len())
                    && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
            });
        if is_reserved {
            return Err(ArticleSlugError::Reserved);
        }
        Ok(slug)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleTitle(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ArticleTitleError {
    #[error("the article heading must not be empty")]
    Empty,
    #[error("the article heading must not be longer than 300 characters")]
    TooLong,
}

impl ArticleTitle {
    pub fn from_document(document: &Document) -> Result<Self, ArticleTitleError> {
        let title = document.title_text();
        if title.is_empty() {
            return Err(ArticleTitleError::Empty);
        }
        if title.chars().count() > MAX_TITLE_LENGTH {
            return Err(ArticleTitleError::TooLong);
        }
        Ok(Self(title))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionSummary(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RevisionSummaryError {
    #[error("summary must not be longer than 500 characters")]
    TooLong,
    #[error("summary contains a disallowed character")]
    DisallowedCharacter,
}

impl RevisionSummary {
    pub fn parse(input: &str) -> Result<Self, RevisionSummaryError> {
        let summary = input.trim();
        if summary.chars().any(is_disallowed_summary_character) {
            return Err(RevisionSummaryError::DisallowedCharacter);
        }
        if summary.chars().count() > MAX_SUMMARY_LENGTH {
            return Err(RevisionSummaryError::TooLong);
        }
        Ok(Self(summary.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_disallowed_summary_character(character: char) -> bool {
    character.is_control() || matches!(character, '\u{2028}' | '\u{2029}')
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn accepts_kebab_case_slugs() {
        for input in [
            "rhemon",
            "open-knowledge",
            "1984",
            "a-1-b",
            &"a".repeat(100),
        ] {
            assert_eq!(ArticleSlug::parse(input).unwrap().as_str(), input);
        }
    }

    #[test]
    fn rejects_slugs_with_invalid_length() {
        for input in ["", &"a".repeat(101)] {
            assert_eq!(
                ArticleSlug::parse(input),
                Err(ArticleSlugError::InvalidLength)
            );
        }
    }

    #[test]
    fn rejects_slugs_outside_lowercase_kebab_case() {
        for input in [
            "Rhemon",
            "open_knowledge",
            "open--knowledge",
            "-open",
            "open-",
            "open knowledge",
            "café",
            "a/b",
        ] {
            assert_eq!(
                ArticleSlug::parse(input),
                Err(ArticleSlugError::InvalidFormat)
            );
        }
    }

    #[test]
    fn rejects_slugs_that_parse_as_identifiers() {
        for input in [
            "0190f5a4-7b1c-7d2e-8f3a-4b5c6d7e8f90",
            "0190f5a47b1c7d2e8f3a4b5c6d7e8f90",
        ] {
            assert_eq!(
                ArticleSlug::parse(input),
                Err(ArticleSlugError::ResemblesIdentifier)
            );
        }
    }

    #[test]
    fn reserves_neutral_slugs_only_for_claims() {
        for input in ["removed-491701234567", "removed-0123456789abcdef01234567"] {
            assert_eq!(ArticleSlug::parse(input).unwrap().as_str(), input);
            assert_eq!(
                ArticleSlug::parse_for_claim(input),
                Err(ArticleSlugError::Reserved)
            );
        }
        for input in ["removed-scenes", "removed-12345", "removed-49170123456x"] {
            assert!(ArticleSlug::parse_for_claim(input).is_ok(), "{input}");
        }
    }

    fn document_titled(title: &str) -> Document {
        let root = "00000000-0000-7000-8000-000000000001";
        let heading = "00000000-0000-7000-8000-000000000002";
        Document::from_value(json!({
            "schema": 1,
            "root": root,
            "nodes": {
                root: { "type": "article", "children": [heading] },
                heading: {
                    "type": "heading",
                    "content": [{ "type": "text", "text": title }]
                }
            }
        }))
        .unwrap()
    }

    #[test]
    fn derives_the_title_from_the_root_heading() {
        let title = ArticleTitle::from_document(&document_titled("  Rhemon  ")).unwrap();

        assert_eq!(title.as_str(), "Rhemon");
    }

    #[test]
    fn rejects_overlong_titles() {
        assert!(ArticleTitle::from_document(&document_titled(&"é".repeat(300))).is_ok());
        assert_eq!(
            ArticleTitle::from_document(&document_titled(&"é".repeat(301))),
            Err(ArticleTitleError::TooLong)
        );
    }

    #[test]
    fn trims_summaries() {
        assert_eq!(
            RevisionSummary::parse("  Fix typo ").unwrap().as_str(),
            "Fix typo"
        );
        assert_eq!(RevisionSummary::parse("").unwrap().as_str(), "");
    }

    #[test]
    fn limits_summary_length_in_characters() {
        assert!(RevisionSummary::parse(&"é".repeat(500)).is_ok());
        assert_eq!(
            RevisionSummary::parse(&"é".repeat(501)),
            Err(RevisionSummaryError::TooLong)
        );
    }

    #[test]
    fn rejects_control_characters_in_summaries() {
        for input in ["Fix\ntypo", "Fix\u{0000}", "Fix\u{2028}typo", "Fix\u{009B}"] {
            assert_eq!(
                RevisionSummary::parse(input),
                Err(RevisionSummaryError::DisallowedCharacter)
            );
        }
    }
}

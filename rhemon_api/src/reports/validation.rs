// SPDX-License-Identifier: AGPL-3.0-only

use url::Url;
use uuid::Uuid;

use super::models::{AffectedIds, ReportCategory, ReportTarget, ReportTargetType};
use crate::accounts::{EmailAddress, is_blank_character, is_spoofing_character};

const MAX_TARGET_URL_CHARACTERS: usize = 2000;
const MAX_DESCRIPTION_CHARACTERS: usize = 5000;
pub(super) const MAX_NOTE_CHARACTERS: usize = 5000;
const MAX_TEXT_LINES: usize = 100;
const MAX_AFFECTED_IDS_PER_KIND: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReportField {
    Category,
    TargetUrl,
    Description,
    ContactEmail,
    Target,
}

impl ReportField {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Category => "category",
            Self::TargetUrl => "target_url",
            Self::Description => "description",
            Self::ContactEmail => "contact_email",
            Self::Target => "target",
        }
    }
}

pub(crate) struct ReportSubmission {
    pub(crate) category: ReportCategory,
    pub(crate) target_url: String,
    pub(crate) description: String,
    pub(crate) contact_email: String,
    pub(crate) target: Option<ReportTarget>,
}

impl ReportSubmission {
    pub(crate) fn parse(
        category: &str,
        target_url: &str,
        description: &str,
        contact_email: &str,
        target: Option<(&str, &str)>,
    ) -> Result<Self, ReportField> {
        Ok(Self {
            category: ReportCategory::parse(category).ok_or(ReportField::Category)?,
            target_url: parse_target_url(target_url).ok_or(ReportField::TargetUrl)?,
            description: parse_text(description, MAX_DESCRIPTION_CHARACTERS)
                .ok_or(ReportField::Description)?,
            contact_email: EmailAddress::parse(contact_email)
                .map_err(|_| ReportField::ContactEmail)?
                .as_str()
                .to_owned(),
            target: target
                .map(|(target_type, id)| parse_target(target_type, id).ok_or(ReportField::Target))
                .transpose()?,
        })
    }
}

fn parse_target(target_type: &str, id: &str) -> Option<ReportTarget> {
    Some(ReportTarget {
        target_type: ReportTargetType::parse(target_type)?,
        id: Uuid::try_parse(id).ok()?,
    })
}

fn parse_target_url(input: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty()
        || input.chars().count() > MAX_TARGET_URL_CHARACTERS
        || input
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
        || input.chars().any(is_spoofing_character)
    {
        return None;
    }
    let url = Url::parse(input).ok()?;
    let has_web_scheme = matches!(url.scheme(), "http" | "https");
    let has_credentials = !url.username().is_empty() || url.password().is_some();
    (has_web_scheme && url.has_host() && !has_credentials).then(|| input.to_owned())
}

pub(super) fn parse_text(input: &str, max_characters: usize) -> Option<String> {
    let normalized = input.replace("\r\n", "\n");
    let text = normalized.trim();
    let disallowed = |character: char| {
        (character.is_control() && character != '\n') || is_spoofing_character(character)
    };
    if text.chars().any(disallowed)
        || text.chars().all(is_blank_character)
        || text.chars().count() > max_characters
        || text.lines().count() > MAX_TEXT_LINES
    {
        return None;
    }
    Some(text.to_owned())
}

pub(super) fn parse_affected(affected: &AffectedIds) -> bool {
    [
        &affected.articles,
        &affected.revisions,
        &affected.media,
        &affected.accounts,
        &affected.comments,
    ]
    .into_iter()
    .all(|ids| ids.len() <= MAX_AFFECTED_IDS_PER_KIND)
}

pub(super) fn is_case_reference(input: &str) -> bool {
    let Some((year, number)) = input.split_once('-') else {
        return false;
    };
    year.len() == 4
        && number.len() >= 6
        && number.len() <= 9
        && year
            .chars()
            .chain(number.chars())
            .all(|character| character.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn submission(
        category: &str,
        url: &str,
        description: &str,
        email: &str,
    ) -> Result<ReportSubmission, ReportField> {
        ReportSubmission::parse(category, url, description, email, None)
    }

    #[test]
    fn accepts_a_valid_submission() {
        let parsed = submission(
            "copyright",
            " https://rhemon.example/wiki/en:topic ",
            " Line one\r\nLine two ",
            "Person@Example.com",
        )
        .unwrap();

        assert_eq!(parsed.category, ReportCategory::Copyright);
        assert_eq!(parsed.target_url, "https://rhemon.example/wiki/en:topic");
        assert_eq!(parsed.description, "Line one\nLine two");
        assert_eq!(parsed.contact_email, "Person@Example.com");
    }

    #[test]
    fn names_the_invalid_field() {
        let valid = ("other", "https://a.example/x", "text", "a@example.com");
        let cases = [
            (("nope", valid.1, valid.2, valid.3), ReportField::Category),
            (
                (valid.0, "ftp://a.example/x", valid.2, valid.3),
                ReportField::TargetUrl,
            ),
            (
                (valid.0, "https://user:pw@a.example/", valid.2, valid.3),
                ReportField::TargetUrl,
            ),
            (
                (valid.0, "https://a.example/a b", valid.2, valid.3),
                ReportField::TargetUrl,
            ),
            (
                (valid.0, "/relative", valid.2, valid.3),
                ReportField::TargetUrl,
            ),
            ((valid.0, valid.1, "", valid.3), ReportField::Description),
            (
                (valid.0, valid.1, "\u{200B}  ", valid.3),
                ReportField::Description,
            ),
            (
                (valid.0, valid.1, "bad\u{202E}", valid.3),
                ReportField::Description,
            ),
            (
                (valid.0, valid.1, "tab\there", valid.3),
                ReportField::Description,
            ),
            (
                (valid.0, valid.1, valid.2, "not an address"),
                ReportField::ContactEmail,
            ),
        ];
        for ((category, url, description, email), field) in cases {
            assert_eq!(
                submission(category, url, description, email).err(),
                Some(field),
                "{url} {description}"
            );
        }
    }

    #[test]
    fn parses_targets_of_known_types() {
        let id = Uuid::now_v7();

        assert_eq!(
            parse_target("comment", &id.to_string()),
            Some(ReportTarget {
                target_type: ReportTargetType::Comment,
                id
            })
        );
        assert_eq!(parse_target("draft", &id.to_string()), None);
        assert_eq!(parse_target("comment", "42"), None);
    }

    #[test]
    fn enforces_length_limits_in_characters() {
        let url = |length: usize| format!("https://a.example/{}", "ä".repeat(length));
        assert!(parse_target_url(&url(MAX_TARGET_URL_CHARACTERS - 18)).is_some());
        assert!(parse_target_url(&url(MAX_TARGET_URL_CHARACTERS - 17)).is_none());
        assert!(parse_text(&"ä".repeat(5000), 5000).is_some());
        assert!(parse_text(&"ä".repeat(5001), 5000).is_none());
        assert!(parse_text(&"a\n".repeat(100), 5000).is_some());
        assert!(parse_text(&"a\n".repeat(101), 5000).is_none());
    }

    #[test]
    fn recognizes_case_references() {
        assert!(is_case_reference("2026-000042"));
        assert!(!is_case_reference("2026-42"));
        assert!(!is_case_reference("26-000042"));
        assert!(!is_case_reference("2026-00004a"));
        assert!(!is_case_reference("../2026"));
    }
}

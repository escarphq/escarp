// SPDX-License-Identifier: AGPL-3.0-only

use url::Url;

use crate::accounts::is_spoofing_character;

const MAX_DESCRIPTION_LENGTH: usize = 2000;
const MAX_CREATOR_LENGTH: usize = 300;
const MAX_LICENSE_LENGTH: usize = 200;
const MAX_URL_LENGTH: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AttributionError {
    #[error("{field} must be at most {max} characters long")]
    TooLong { field: &'static str, max: usize },
    #[error("{field} contains characters that are not allowed")]
    InvalidCharacters { field: &'static str },
    #[error("{field} must be an http or https URL")]
    InvalidUrl { field: &'static str },
}

#[derive(Debug, Default)]
pub struct AttributionChanges<'a> {
    pub description: Option<&'a str>,
    pub creator: Option<&'a str>,
    pub source_url: Option<&'a str>,
    pub license: Option<&'a str>,
    pub license_url: Option<&'a str>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct AttributionUpdate {
    pub(super) description: Option<String>,
    pub(super) creator: Option<String>,
    pub(super) source_url: Option<Option<String>>,
    pub(super) license: Option<String>,
    pub(super) license_url: Option<Option<String>>,
}

impl AttributionUpdate {
    pub fn parse(changes: &AttributionChanges<'_>) -> Result<Self, AttributionError> {
        Ok(Self {
            description: changes
                .description
                .map(|value| parse_text("description", value, MAX_DESCRIPTION_LENGTH, true))
                .transpose()?,
            creator: changes
                .creator
                .map(|value| parse_text("creator", value, MAX_CREATOR_LENGTH, false))
                .transpose()?,
            source_url: changes
                .source_url
                .map(|value| parse_url("source_url", value))
                .transpose()?,
            license: changes
                .license
                .map(|value| parse_text("license", value, MAX_LICENSE_LENGTH, false))
                .transpose()?,
            license_url: changes
                .license_url
                .map(|value| parse_url("license_url", value))
                .transpose()?,
        })
    }
}

fn parse_text(
    field: &'static str,
    value: &str,
    max: usize,
    multiline: bool,
) -> Result<String, AttributionError> {
    let value = value.trim();
    if value.chars().count() > max {
        return Err(AttributionError::TooLong { field, max });
    }
    let allowed = |character: char| {
        !is_spoofing_character(character)
            && (!character.is_control() || (multiline && character == '\n'))
    };
    if !value.chars().all(allowed) {
        return Err(AttributionError::InvalidCharacters { field });
    }
    Ok(value.to_owned())
}

fn parse_url(field: &'static str, value: &str) -> Result<Option<String>, AttributionError> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    let too_long = AttributionError::TooLong {
        field,
        max: MAX_URL_LENGTH,
    };
    if value.len() > MAX_URL_LENGTH {
        return Err(too_long);
    }
    let url = Url::parse(value).map_err(|_| AttributionError::InvalidUrl { field })?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(AttributionError::InvalidUrl { field });
    }
    let url = String::from(url);
    if url.len() > MAX_URL_LENGTH {
        return Err(too_long);
    }
    Ok(Some(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_source(source_url: &str) -> AttributionChanges<'_> {
        AttributionChanges {
            source_url: Some(source_url),
            ..AttributionChanges::default()
        }
    }

    #[test]
    fn trims_text_and_normalizes_urls() {
        let update = AttributionUpdate::parse(&AttributionChanges {
            description: Some("Line one\nLine two"),
            creator: Some(" Ada Lovelace "),
            source_url: Some("https://Example.org/a b"),
            license_url: Some(""),
            ..AttributionChanges::default()
        })
        .unwrap();

        assert_eq!(update.creator.as_deref(), Some("Ada Lovelace"));
        assert_eq!(update.description.as_deref(), Some("Line one\nLine two"));
        assert_eq!(
            update.source_url,
            Some(Some("https://example.org/a%20b".to_owned()))
        );
        assert_eq!(update.license_url, Some(None));
        assert_eq!(update.license, None);
    }

    #[test]
    fn rejects_unsafe_urls() {
        for url in [
            "javascript:alert(1)",
            "data:image/png;base64,AAAA",
            "ftp://example.org/file",
            "not a url",
        ] {
            assert_eq!(
                AttributionUpdate::parse(&with_source(url)),
                Err(AttributionError::InvalidUrl {
                    field: "source_url"
                }),
                "{url}"
            );
        }
    }

    #[test]
    fn rejects_spoofing_and_control_characters() {
        for creator in ["right\u{202E}left", "bell\u{7}", "two\nlines"] {
            let changes = AttributionChanges {
                creator: Some(creator),
                ..AttributionChanges::default()
            };

            assert_eq!(
                AttributionUpdate::parse(&changes),
                Err(AttributionError::InvalidCharacters { field: "creator" }),
                "{creator:?}"
            );
        }
    }

    #[test]
    fn limits_field_lengths() {
        let long = "a".repeat(MAX_DESCRIPTION_LENGTH + 1);
        let changes = AttributionChanges {
            description: Some(&long),
            ..AttributionChanges::default()
        };

        assert_eq!(
            AttributionUpdate::parse(&changes),
            Err(AttributionError::TooLong {
                field: "description",
                max: MAX_DESCRIPTION_LENGTH
            })
        );
    }
}

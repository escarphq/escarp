// SPDX-License-Identifier: AGPL-3.0-only

use url::Url;

use super::models::BotCapability;
use crate::{
    accounts::{Biography, Username, UsernameError},
    moderation::parse_text,
};

const MAX_SOURCE_URL_LENGTH: usize = 2000;
const MAX_TOKEN_NAME_CHARACTERS: usize = 60;
const MAX_REQUEST_REASON_CHARACTERS: usize = 1000;
const MAX_REQUEST_REASON_LINES: usize = 20;
const MAX_MODERATION_TEXT_CHARACTERS: usize = 500;
const MAX_MODERATION_TEXT_LINES: usize = 10;
const TOKEN_LIFETIMES_IN_DAYS: [i32; 4] = [30, 90, 180, 365];
pub(super) const DEFAULT_TOKEN_LIFETIME_IN_DAYS: i32 = 90;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum BotInputError {
    #[error(transparent)]
    Username(UsernameError),
    #[error("description must be plain text of 1 to 500 characters and at most 10 lines")]
    Description,
    #[error("source_url must be an absolute https URL without credentials")]
    SourceUrl,
    #[error("the current bot rules must be accepted")]
    RulesNotAccepted,
    #[error("token name must be plain text of 1 to 60 characters")]
    TokenName,
    #[error("scopes must be a list of known capabilities without duplicates")]
    Scope,
    #[error("expires_in_days must be 30, 90, 180, 365 or null")]
    Expiry,
    #[error("capability is unknown")]
    Capability,
    #[error("reason must be plain text of 1 to 1000 characters")]
    Reason,
    #[error("note must be plain text of 1 to 500 characters and at most 10 lines")]
    Note,
    #[error("reason must be plain text of 1 to 500 characters and at most 10 lines")]
    DisableReason,
}

pub(crate) struct BotDetails {
    pub(crate) description: Biography,
    pub(crate) source_url: Option<String>,
}

pub(crate) struct NewBot {
    pub(crate) username: Username,
    pub(crate) details: BotDetails,
    pub(crate) rules_version: String,
}

pub(crate) struct NewToken {
    pub(crate) name: String,
    pub(crate) scopes: Vec<BotCapability>,
    pub(crate) expires_in_days: Option<i32>,
}

pub(crate) struct BotChanges {
    pub(crate) description: Option<Biography>,
    pub(crate) source_url: Option<Option<String>>,
}

impl BotDetails {
    pub(crate) fn parse(
        description: &str,
        source_url: Option<&str>,
    ) -> Result<Self, BotInputError> {
        Ok(Self {
            description: parse_description(description)?,
            source_url: parse_optional_source_url(source_url)?,
        })
    }
}

impl BotChanges {
    pub(crate) fn parse(
        description: Option<&str>,
        source_url: Option<Option<&str>>,
    ) -> Result<Self, BotInputError> {
        Ok(Self {
            description: description.map(parse_description).transpose()?,
            source_url: source_url.map(parse_optional_source_url).transpose()?,
        })
    }
}

fn parse_description(input: &str) -> Result<Biography, BotInputError> {
    let description = Biography::parse(input).map_err(|_| BotInputError::Description)?;
    if description.as_str().is_empty() {
        return Err(BotInputError::Description);
    }
    Ok(description)
}

fn parse_optional_source_url(input: Option<&str>) -> Result<Option<String>, BotInputError> {
    input
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .map(parse_source_url)
        .transpose()
}

impl NewBot {
    pub(crate) fn parse(
        username: &str,
        details: BotDetails,
        accepted_rules: &str,
        current_rules: &str,
    ) -> Result<Self, BotInputError> {
        let username = Username::parse_for_bot(username).map_err(BotInputError::Username)?;
        Ok(Self {
            username,
            details,
            rules_version: parse_rules_acceptance(accepted_rules, current_rules)?.to_owned(),
        })
    }
}

fn parse_rules_acceptance<'a>(
    accepted_rules: &str,
    current_rules: &'a str,
) -> Result<&'a str, BotInputError> {
    if accepted_rules != current_rules {
        return Err(BotInputError::RulesNotAccepted);
    }
    Ok(current_rules)
}

impl NewToken {
    pub(crate) fn parse(
        name: &str,
        scopes: &[String],
        expires_in_days: Option<Option<i64>>,
    ) -> Result<Self, BotInputError> {
        let name =
            parse_text(name, MAX_TOKEN_NAME_CHARACTERS, 1).ok_or(BotInputError::TokenName)?;
        let mut parsed = Vec::with_capacity(scopes.len());
        for scope in scopes {
            let capability = BotCapability::parse(scope).ok_or(BotInputError::Scope)?;
            if parsed.contains(&capability) {
                return Err(BotInputError::Scope);
            }
            parsed.push(capability);
        }
        parsed.sort_unstable();
        let expires_in_days = match expires_in_days {
            None => Some(DEFAULT_TOKEN_LIFETIME_IN_DAYS),
            Some(None) => None,
            Some(Some(days)) => Some(
                TOKEN_LIFETIMES_IN_DAYS
                    .into_iter()
                    .find(|lifetime| i64::from(*lifetime) == days)
                    .ok_or(BotInputError::Expiry)?,
            ),
        };
        Ok(Self {
            name,
            scopes: parsed,
            expires_in_days,
        })
    }
}

pub(crate) fn parse_capability(input: &str) -> Result<BotCapability, BotInputError> {
    BotCapability::parse(input).ok_or(BotInputError::Capability)
}

pub(crate) fn parse_request_reason(input: &str) -> Result<String, BotInputError> {
    parse_text(
        input,
        MAX_REQUEST_REASON_CHARACTERS,
        MAX_REQUEST_REASON_LINES,
    )
    .ok_or(BotInputError::Reason)
}

pub(crate) fn parse_decision_note(input: &str) -> Result<String, BotInputError> {
    parse_text(
        input,
        MAX_MODERATION_TEXT_CHARACTERS,
        MAX_MODERATION_TEXT_LINES,
    )
    .ok_or(BotInputError::Note)
}

pub(crate) fn parse_disable_reason(input: &str) -> Result<String, BotInputError> {
    parse_text(
        input,
        MAX_MODERATION_TEXT_CHARACTERS,
        MAX_MODERATION_TEXT_LINES,
    )
    .ok_or(BotInputError::DisableReason)
}

fn parse_source_url(input: &str) -> Result<String, BotInputError> {
    if input.len() > MAX_SOURCE_URL_LENGTH {
        return Err(BotInputError::SourceUrl);
    }
    let url = Url::parse(input).map_err(|_| BotInputError::SourceUrl)?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(BotInputError::SourceUrl);
    }
    let serialized = url.to_string();
    if serialized.len() > MAX_SOURCE_URL_LENGTH {
        return Err(BotInputError::SourceUrl);
    }
    Ok(serialized)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn details() -> BotDetails {
        BotDetails::parse("Fixes common typos.", None).unwrap()
    }

    #[test]
    fn requires_the_bot_suffix_and_current_rules() {
        let bot = NewBot::parse("typobot", details(), "2026-12-31", "2026-12-31").unwrap();
        assert_eq!(bot.rules_version, "2026-12-31");
        assert_eq!(
            NewBot::parse("typo", details(), "2026-12-31", "2026-12-31").err(),
            Some(BotInputError::Username(UsernameError::MissingBotSuffix))
        );
        assert_eq!(
            NewBot::parse("typobot", details(), "1", "2026-12-31").err(),
            Some(BotInputError::RulesNotAccepted)
        );
    }

    #[test]
    fn accepts_only_https_source_urls_without_credentials() {
        let parsed = BotDetails::parse("Bot", Some(" https://example.org/bot ")).unwrap();
        assert_eq!(
            parsed.source_url.as_deref(),
            Some("https://example.org/bot")
        );
        assert!(
            BotDetails::parse("Bot", Some(""))
                .unwrap()
                .source_url
                .is_none()
        );
        for rejected in [
            "http://example.org",
            "javascript:alert(1)",
            "https://user:secret@example.org",
            "https://user@example.org",
            "example.org",
            &format!("https://example.org/{}", "a".repeat(2000)),
        ] {
            assert_eq!(
                BotDetails::parse("Bot", Some(rejected)).err(),
                Some(BotInputError::SourceUrl),
                "{rejected}"
            );
        }
    }

    #[test]
    fn requires_a_description() {
        for rejected in ["", "   ", "\u{200b}", "line\u{202e}"] {
            assert_eq!(
                BotDetails::parse(rejected, None).err(),
                Some(BotInputError::Description)
            );
        }
    }

    #[test]
    fn parses_token_lifetimes() {
        let lifetime = |input| NewToken::parse("ci", &[], input).map(|token| token.expires_in_days);
        assert_eq!(lifetime(None), Ok(Some(90)));
        assert_eq!(lifetime(Some(None)), Ok(None));
        for days in [30, 90, 180, 365] {
            assert_eq!(lifetime(Some(Some(days))), Ok(Some(days as i32)));
        }
        for days in [0, 1, 31, 366, -30] {
            assert_eq!(lifetime(Some(Some(days))), Err(BotInputError::Expiry));
        }
    }

    #[test]
    fn parses_token_scopes() {
        let scopes = |input: &[&str]| {
            let input: Vec<String> = input.iter().map(|scope| (*scope).to_owned()).collect();
            NewToken::parse("ci", &input, None).map(|token| token.scopes)
        };
        assert_eq!(
            scopes(&["articles.edit", "articles.create"]),
            Ok(vec![
                BotCapability::ArticlesCreate,
                BotCapability::ArticlesEdit
            ])
        );
        assert_eq!(scopes(&[]), Ok(vec![]));
        for rejected in [
            &["articles.edit", "articles.edit"][..],
            &["roles.manage"],
            &[""],
        ] {
            assert_eq!(scopes(rejected), Err(BotInputError::Scope));
        }
    }

    #[test]
    fn rejects_unusable_token_names() {
        for rejected in ["", " ", "a\nb", &"a".repeat(61)] {
            assert_eq!(
                NewToken::parse(rejected, &[], None).err(),
                Some(BotInputError::TokenName),
                "{rejected}"
            );
        }
    }
}

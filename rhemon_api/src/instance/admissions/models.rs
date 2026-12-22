// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

use crate::{
    accounts::{IdentityId, Username},
    moderation::ActorReference,
    pagination::{PageSize, TimestampCursor},
};

const INVITATION: &str = "invitation";
const ADMINISTRATOR: &str = "administrator";
const COMMAND_LINE: &str = "command_line";
const MAX_PREFIX_LENGTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AdmissionSource {
    Invitation(Uuid),
    Administrator(IdentityId),
    CommandLine,
}

impl AdmissionSource {
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Invitation(_) => INVITATION,
            Self::Administrator(_) => ADMINISTRATOR,
            Self::CommandLine => COMMAND_LINE,
        }
    }

    pub(super) fn invitation(self) -> Option<Uuid> {
        match self {
            Self::Invitation(id) => Some(id),
            Self::Administrator(_) | Self::CommandLine => None,
        }
    }

    pub(super) fn granted_by(self) -> Option<IdentityId> {
        match self {
            Self::Administrator(id) => Some(id),
            Self::Invitation(_) | Self::CommandLine => None,
        }
    }
}

pub(super) enum AccountSelector {
    Id(Uuid),
    Username(Username),
}

#[derive(sqlx::FromRow)]
pub(super) struct SelectedAccount {
    pub(super) id: IdentityId,
    pub(super) is_verified_user: bool,
}

#[derive(Debug, Serialize)]
pub(super) struct Admission {
    pub(super) account: ActorReference,
    pub(super) source: String,
    pub(super) invitation_id: Option<Uuid>,
    pub(super) granted_by: Option<ActorReference>,
    pub(super) granted_at: String,
    #[serde(skip)]
    pub(super) granted_at_micros: i64,
}

impl Admission {
    pub(super) fn cursor(&self) -> TimestampCursor {
        TimestampCursor {
            micros: self.granted_at_micros,
            id: self.account.id,
        }
    }
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(super) struct PendingAccount {
    pub(super) id: Uuid,
    pub(super) username: String,
    pub(super) display_name: String,
    pub(super) registered_at: String,
    pub(super) verified_at: Option<String>,
    pub(super) restricted: Option<bool>,
    #[serde(skip)]
    pub(super) registered_at_micros: i64,
}

impl PendingAccount {
    pub(super) fn cursor(&self) -> TimestampCursor {
        TimestampCursor {
            micros: self.registered_at_micros,
            id: self.id,
        }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct PendingAccountPage {
    pub(super) accounts: Vec<PendingAccount>,
    pub(super) next_cursor: Option<String>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(super) struct AdmissionSummary {
    pub(super) admitted: i64,
    pub(super) waiting: i64,
}

pub(super) struct AdmissionFilter {
    pub(super) username_prefix: Option<String>,
    pub(super) source: Option<&'static str>,
}

pub(super) struct AdmissionPageRequest {
    pub(super) before: Option<TimestampCursor>,
    pub(super) size: PageSize,
}

#[derive(Debug, Serialize)]
pub(super) struct AdmissionPage {
    pub(super) admissions: Vec<Admission>,
    pub(super) next_cursor: Option<String>,
}

pub(super) fn parse_source(input: &str) -> Option<&'static str> {
    [INVITATION, ADMINISTRATOR, COMMAND_LINE]
        .into_iter()
        .find(|source| *source == input)
}

pub(super) fn parse_username_prefix(input: &str) -> Option<String> {
    let has_valid_length = (1..=MAX_PREFIX_LENGTH).contains(&input.len());
    let has_valid_characters = input
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.'));
    (has_valid_length && has_valid_characters).then(|| input.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_username_prefixes() {
        assert_eq!(parse_username_prefix("Jane_"), Some("jane_".to_owned()));
        assert_eq!(parse_username_prefix("j.d"), Some("j.d".to_owned()));
        let too_long = "a".repeat(MAX_PREFIX_LENGTH + 1);
        for input in ["", "%", "a b", "a\0", "\u{e4}", too_long.as_str()] {
            assert_eq!(parse_username_prefix(input), None, "{input:?}");
        }
    }

    #[test]
    fn parses_every_source() {
        for source in [
            AdmissionSource::Invitation(Uuid::now_v7()),
            AdmissionSource::Administrator(IdentityId::generate()),
            AdmissionSource::CommandLine,
        ] {
            assert_eq!(parse_source(source.key()), Some(source.key()));
        }
        assert_eq!(parse_source("Invitation"), None);
    }
}

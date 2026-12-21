// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

use crate::{
    accounts::{EmailAddress, EmailAddressError},
    moderation::{ActorReference, is_complete_timestamp, parse_text},
};

const MAX_NOTE_CHARACTERS: usize = 500;
const MAX_NOTE_LINES: usize = 20;
const MAX_VALIDITY_DAYS: u16 = 3650;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum InvitationKind {
    Personal,
    Transferable,
}

impl InvitationKind {
    pub const ALL: [Self; 2] = [Self::Personal, Self::Transferable];

    pub fn key(self) -> &'static str {
        match self {
            Self::Personal => "personal",
            Self::Transferable => "transferable",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum InvitationStatus {
    Active,
    PendingVerification,
    Redeemed,
    Expired,
    Revoked,
}

impl InvitationStatus {
    pub const ALL: [Self; 5] = [
        Self::Active,
        Self::PendingVerification,
        Self::Redeemed,
        Self::Expired,
        Self::Revoked,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::PendingVerification => "pending_verification",
            Self::Redeemed => "redeemed",
            Self::Expired => "expired",
            Self::Revoked => "revoked",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.key() == key)
    }

    pub(super) fn is_used(self) -> bool {
        matches!(self, Self::PendingVerification | Self::Redeemed)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct InvitationFilter {
    pub status: Option<InvitationStatus>,
    pub kind: Option<InvitationKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvitationExpiry {
    Never,
    At(String),
    AfterDays(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvitationInputError {
    #[error(transparent)]
    Email(#[from] EmailAddressError),
    #[error("expires_at must be a future time such as 2030-01-31T12:00:00Z")]
    ExpiresAt,
    #[error("an invitation can be valid for 1 to 3650 days")]
    ValidityDays,
    #[error("the note must be plain text with 1 to 500 characters and at most 20 lines")]
    Note,
}

pub struct NewInvitation {
    pub(super) email: Option<EmailAddress>,
    pub(super) expiry: InvitationExpiry,
    pub(super) note: Option<String>,
}

impl NewInvitation {
    pub fn parse(
        email: Option<&str>,
        expiry: InvitationExpiry,
        note: Option<&str>,
    ) -> Result<Self, InvitationInputError> {
        let email = email.map(EmailAddress::parse).transpose()?;
        match &expiry {
            InvitationExpiry::At(timestamp) if !is_complete_timestamp(timestamp) => {
                return Err(InvitationInputError::ExpiresAt);
            }
            InvitationExpiry::AfterDays(days) if !(1..=MAX_VALIDITY_DAYS).contains(days) => {
                return Err(InvitationInputError::ValidityDays);
            }
            _ => {}
        }
        let note = note
            .map(|note| {
                parse_text(note, MAX_NOTE_CHARACTERS, MAX_NOTE_LINES)
                    .ok_or(InvitationInputError::Note)
            })
            .transpose()?;
        Ok(Self {
            email,
            expiry,
            note,
        })
    }

    pub(super) fn kind(&self) -> InvitationKind {
        if self.email.is_some() {
            InvitationKind::Personal
        } else {
            InvitationKind::Transferable
        }
    }
}

#[derive(Serialize)]
pub struct Invitation {
    pub id: Uuid,
    pub kind: InvitationKind,
    pub status: InvitationStatus,
    pub email: Option<String>,
    pub note: Option<String>,
    pub created_at: String,
    pub created_by: Option<ActorReference>,
    pub expires_at: Option<String>,
    pub redeemed_at: Option<String>,
    pub account: Option<ActorReference>,
    pub revoked_at: Option<String>,
    pub revoked_by: Option<ActorReference>,
    pub personal_data_erased_at: Option<String>,
}

#[derive(Serialize)]
pub struct CreatedInvitation {
    pub invitation: Invitation,
    pub code: String,
    pub link: String,
}

#[derive(Serialize)]
pub struct InvitationPage {
    pub invitations: Vec<Invitation>,
    pub next_cursor: Option<Uuid>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_makes_an_invitation_personal() {
        let personal =
            NewInvitation::parse(Some("jane@example.com"), InvitationExpiry::Never, None)
                .ok()
                .unwrap();
        let transferable =
            NewInvitation::parse(None, InvitationExpiry::Never, Some(" For the club "))
                .ok()
                .unwrap();

        assert_eq!(personal.kind(), InvitationKind::Personal);
        assert_eq!(transferable.kind(), InvitationKind::Transferable);
        assert_eq!(transferable.note.as_deref(), Some("For the club"));
    }

    #[test]
    fn rejects_an_invalid_address_or_expiry() {
        let days = InvitationExpiry::AfterDays;
        let invalid_address = InvitationInputError::Email(EmailAddressError::Invalid);
        for (email, expiry, expected) in [
            (Some(""), InvitationExpiry::Never, Some(invalid_address)),
            (Some("jane"), InvitationExpiry::Never, Some(invalid_address)),
            (
                None,
                InvitationExpiry::At("tomorrow".to_owned()),
                Some(InvitationInputError::ExpiresAt),
            ),
            (None, days(0), Some(InvitationInputError::ValidityDays)),
            (None, days(3651), Some(InvitationInputError::ValidityDays)),
            (None, days(1), None),
            (None, days(3650), None),
        ] {
            let result = NewInvitation::parse(email, expiry.clone(), None);
            assert_eq!(result.err(), expected, "{expiry:?}");
        }
    }

    #[test]
    fn accepts_only_short_visible_notes() {
        let longest = "a".repeat(MAX_NOTE_CHARACTERS);
        let too_long = format!("{longest}a");
        for (note, expected) in [
            (longest.as_str(), None),
            (too_long.as_str(), Some(InvitationInputError::Note)),
            (" \u{200B}", Some(InvitationInputError::Note)),
            ("\u{202E}hidden", Some(InvitationInputError::Note)),
            ("\u{1B}[31mred", Some(InvitationInputError::Note)),
        ] {
            let result = NewInvitation::parse(None, InvitationExpiry::Never, Some(note));
            assert_eq!(result.err(), expected, "{note:?}");
        }
    }

    #[test]
    fn keys_round_trip() {
        for status in InvitationStatus::ALL {
            assert_eq!(InvitationStatus::parse(status.key()), Some(status));
            assert_eq!(serde_json::to_value(status).unwrap(), status.key());
        }
        for kind in InvitationKind::ALL {
            assert_eq!(InvitationKind::parse(kind.key()), Some(kind));
            assert_eq!(serde_json::to_value(kind).unwrap(), kind.key());
        }
        assert_eq!(InvitationStatus::parse("Active"), None);
    }
}

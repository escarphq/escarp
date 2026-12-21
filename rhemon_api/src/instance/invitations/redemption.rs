// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::{InvitationCode, status::redeemed_by_expired_registration};
use crate::{
    accounts::{EmailAddress, IdentityId},
    error::ApiError,
    instance::{AdmissionSource, RegistrationMode, insert_admission},
    moderation::utc_timestamp,
};

const PERSONAL: &str = "personal";

#[derive(Clone)]
pub(crate) struct PresentedInvitation {
    code_hash: Option<[u8; 32]>,
}

impl PresentedInvitation {
    pub(crate) fn from_input(input: &str) -> Self {
        Self {
            code_hash: InvitationCode::parse(input).map(|code| code.hash()),
        }
    }

    pub(super) fn code_hash(&self) -> Option<&[u8]> {
        self.code_hash.as_ref().map(<[u8; 32]>::as_slice)
    }
}

impl fmt::Debug for PresentedInvitation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PresentedInvitation(redacted)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvitationRejection {
    #[error("the invitation code is invalid")]
    Invalid,
    #[error("the invitation has expired")]
    Expired,
    #[error("the invitation was revoked")]
    Revoked,
    #[error("the invitation was already used")]
    Redeemed,
    #[error("the invitation is for a different email address")]
    EmailMismatch,
}

impl From<InvitationRejection> for ApiError {
    fn from(rejection: InvitationRejection) -> Self {
        match rejection {
            InvitationRejection::Invalid => Self::invalid_request("invitation_invalid", rejection),
            InvitationRejection::Expired => Self::conflict("invitation_expired", rejection),
            InvitationRejection::Revoked => Self::conflict("invitation_revoked", rejection),
            InvitationRejection::Redeemed => Self::conflict("invitation_redeemed", rejection),
            InvitationRejection::EmailMismatch => {
                Self::conflict("invitation_email_mismatch", rejection)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RegistrationRejection {
    #[error("registration is closed on this instance")]
    Closed,
    #[error("registration on this instance requires an invitation")]
    InvitationRequired,
    #[error(transparent)]
    Invitation(#[from] InvitationRejection),
}

impl From<RegistrationRejection> for ApiError {
    fn from(rejection: RegistrationRejection) -> Self {
        match rejection {
            RegistrationRejection::Closed => Self::forbidden("registration_closed", rejection),
            RegistrationRejection::InvitationRequired => {
                Self::forbidden("invitation_required", rejection)
            }
            RegistrationRejection::Invitation(rejection) => rejection.into(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum RedemptionError {
    #[error(transparent)]
    Rejected(#[from] RegistrationRejection),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<InvitationRejection> for RedemptionError {
    fn from(rejection: InvitationRejection) -> Self {
        Self::Rejected(rejection.into())
    }
}

impl From<RedemptionError> for ApiError {
    fn from(error: RedemptionError) -> Self {
        match error {
            RedemptionError::Rejected(rejection) => rejection.into(),
            RedemptionError::Database(error) => Self::internal(error),
        }
    }
}

#[derive(sqlx::FromRow)]
struct InvitationRow {
    id: Uuid,
    kind: String,
    normalized_email_address: Option<String>,
    expires_at: Option<String>,
    revoked: bool,
    redeemed: bool,
    expired: bool,
}

pub(crate) struct UsableInvitation {
    id: Uuid,
    pub(super) kind: String,
    pub(super) expires_at: Option<String>,
    bound_address: Option<String>,
}

impl UsableInvitation {
    fn require_recipient(&self, email: &EmailAddress) -> Result<(), InvitationRejection> {
        match &self.bound_address {
            Some(address) if address != email.normalized() => {
                Err(InvitationRejection::EmailMismatch)
            }
            _ => Ok(()),
        }
    }
}

impl TryFrom<InvitationRow> for UsableInvitation {
    type Error = InvitationRejection;

    fn try_from(row: InvitationRow) -> Result<Self, Self::Error> {
        if row.revoked {
            return Err(InvitationRejection::Revoked);
        }
        if row.redeemed {
            return Err(InvitationRejection::Redeemed);
        }
        let lost_its_address = row.kind == PERSONAL && row.normalized_email_address.is_none();
        if row.expired || lost_its_address {
            return Err(InvitationRejection::Expired);
        }
        Ok(Self {
            id: row.id,
            kind: row.kind,
            expires_at: row.expires_at,
            bound_address: row.normalized_email_address,
        })
    }
}

pub(crate) async fn find_usable_invitation(
    executor: impl PgExecutor<'_>,
    presented: &PresentedInvitation,
) -> Result<UsableInvitation, RedemptionError> {
    let Some(code_hash) = presented.code_hash() else {
        return Err(InvitationRejection::Invalid.into());
    };
    let row: Option<InvitationRow> = sqlx::query_as(concat!(
        "SELECT id, kind, normalized_email_address, ",
        utc_timestamp!("expires_at"),
        " AS expires_at,
                revoked_at IS NOT NULL AS revoked,
                redeemed_at IS NOT NULL AND NOT ",
        redeemed_by_expired_registration!(),
        " AS redeemed,
                COALESCE(expires_at <= now(), false) AS expired
         FROM instance_invitations
         WHERE code_hash = $1",
    ))
    .bind(code_hash)
    .fetch_optional(executor)
    .await?;
    let row = row.ok_or(InvitationRejection::Invalid)?;
    Ok(UsableInvitation::try_from(row)?)
}

pub(crate) async fn require_registration_access(
    connection: &mut PgConnection,
    mode: RegistrationMode,
    presented: Option<&PresentedInvitation>,
    email: &EmailAddress,
) -> Result<Option<UsableInvitation>, RedemptionError> {
    match (mode, presented) {
        (RegistrationMode::Closed, _) => Err(RegistrationRejection::Closed.into()),
        (RegistrationMode::InvitationOnly, None) => {
            Err(RegistrationRejection::InvitationRequired.into())
        }
        (RegistrationMode::Open, None) => Ok(None),
        (RegistrationMode::InvitationOnly | RegistrationMode::Open, Some(presented)) => {
            let invitation = find_usable_invitation(connection, presented).await?;
            invitation.require_recipient(email)?;
            Ok(Some(invitation))
        }
    }
}

pub(crate) async fn redeem_invitation(
    connection: &mut PgConnection,
    invitation: &UsableInvitation,
    identity: IdentityId,
) -> Result<(), RedemptionError> {
    let redeemed = sqlx::query(
        "UPDATE instance_invitations SET redeemed_at = now(), redeemed_by = $2
         WHERE id = $1 AND redeemed_at IS NULL AND revoked_at IS NULL",
    )
    .bind(invitation.id)
    .bind(identity)
    .execute(&mut *connection)
    .await?;
    if redeemed.rows_affected() == 0 {
        return Err(InvitationRejection::Redeemed.into());
    }
    insert_admission(
        connection,
        identity,
        AdmissionSource::Invitation(invitation.id),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn active_personal_invitation() -> InvitationRow {
        InvitationRow {
            id: Uuid::nil(),
            kind: PERSONAL.to_owned(),
            normalized_email_address: Some("jane@example.com".to_owned()),
            expires_at: None,
            revoked: false,
            redeemed: false,
            expired: false,
        }
    }

    #[test]
    fn a_personal_invitation_without_its_address_is_not_usable() {
        let erased = InvitationRow {
            normalized_email_address: None,
            ..active_personal_invitation()
        };

        assert!(UsableInvitation::try_from(active_personal_invitation()).is_ok());
        assert_eq!(
            UsableInvitation::try_from(erased).err(),
            Some(InvitationRejection::Expired)
        );
    }

    #[test]
    fn hides_presented_codes_in_debug_output() {
        let presented = PresentedInvitation::from_input("RHMN-0123A-BCDEF-GHJKM-NPQRS");

        assert!(presented.code_hash().is_some());
        assert_eq!(format!("{presented:?}"), "PresentedInvitation(redacted)");
    }
}

// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;

use crate::{accounts::IdentityId, moderation::utc_timestamp};

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ExportedAdmission {
    source: String,
    granted_at: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ExportedInvitation {
    kind: String,
    redeemed_at: String,
}

pub(crate) async fn find_exported_admission(
    pool: &PgPool,
    account: IdentityId,
) -> Result<Option<ExportedAdmission>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT source, ",
        utc_timestamp!("granted_at"),
        " AS granted_at
         FROM instance_admissions
         WHERE identity_id = $1"
    ))
    .bind(account)
    .fetch_optional(pool)
    .await
}

pub(crate) async fn find_exported_invitation(
    pool: &PgPool,
    account: IdentityId,
) -> Result<Option<ExportedInvitation>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT kind, ",
        utc_timestamp!("redeemed_at"),
        " AS redeemed_at
         FROM instance_invitations
         WHERE redeemed_by = $1"
    ))
    .bind(account)
    .fetch_optional(pool)
    .await
}

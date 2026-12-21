// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use super::{
    code::InvitationCode,
    models::{
        Invitation, InvitationExpiry, InvitationFilter, InvitationKind, InvitationStatus,
        NewInvitation,
    },
    status::invitation_status,
};
use crate::{
    accounts::{EmailAddress, IdentityId},
    moderation::{ActorReference, utc_timestamp},
};

macro_rules! select_invitations {
    ($condition:expr) => {
        concat!(
            "SELECT instance_invitations.id, instance_invitations.kind,
                    current_status.value AS status,
                    instance_invitations.email_address, instance_invitations.note, ",
            utc_timestamp!("instance_invitations.created_at"),
            " AS created_at,
                    instance_invitations.created_by, creators.username AS created_by_username, ",
            utc_timestamp!("instance_invitations.expires_at"),
            " AS expires_at, ",
            utc_timestamp!("instance_invitations.redeemed_at"),
            " AS redeemed_at,
                    instance_invitations.redeemed_by,
                    redeemers.username AS redeemed_by_username, ",
            utc_timestamp!("instance_invitations.revoked_at"),
            " AS revoked_at,
                    instance_invitations.revoked_by, revokers.username AS revoked_by_username, ",
            utc_timestamp!("instance_invitations.personal_data_erased_at"),
            " AS personal_data_erased_at
             FROM instance_invitations
             CROSS JOIN LATERAL (SELECT ",
            invitation_status!(),
            " AS value) AS current_status
             LEFT JOIN identities AS creators ON creators.id = instance_invitations.created_by
             LEFT JOIN identities AS redeemers ON redeemers.id = instance_invitations.redeemed_by
             LEFT JOIN identities AS revokers ON revokers.id = instance_invitations.revoked_by
             WHERE ",
            $condition
        )
    };
}

#[derive(sqlx::FromRow)]
struct InvitationRow {
    id: Uuid,
    kind: InvitationKind,
    status: InvitationStatus,
    email_address: Option<String>,
    note: Option<String>,
    created_at: String,
    created_by: Option<Uuid>,
    created_by_username: Option<String>,
    expires_at: Option<String>,
    redeemed_at: Option<String>,
    redeemed_by: Option<Uuid>,
    redeemed_by_username: Option<String>,
    revoked_at: Option<String>,
    revoked_by: Option<Uuid>,
    revoked_by_username: Option<String>,
    personal_data_erased_at: Option<String>,
}

impl From<InvitationRow> for Invitation {
    fn from(row: InvitationRow) -> Self {
        let is_used = row.status.is_used();
        Self {
            id: row.id,
            kind: row.kind,
            status: row.status,
            email: row.email_address,
            note: row.note,
            created_at: row.created_at,
            created_by: ActorReference::from_columns(row.created_by, row.created_by_username),
            expires_at: row.expires_at,
            redeemed_at: row.redeemed_at.filter(|_| is_used),
            account: ActorReference::from_columns(row.redeemed_by, row.redeemed_by_username)
                .filter(|_| is_used),
            revoked_at: row.revoked_at,
            revoked_by: ActorReference::from_columns(row.revoked_by, row.revoked_by_username),
            personal_data_erased_at: row.personal_data_erased_at,
        }
    }
}

pub(super) async fn insert_invitation(
    connection: &mut PgConnection,
    id: Uuid,
    code: &InvitationCode,
    invitation: &NewInvitation,
    actor: Option<IdentityId>,
) -> Result<(), sqlx::Error> {
    let (expires_at, validity_days) = match &invitation.expiry {
        InvitationExpiry::Never => (None, None),
        InvitationExpiry::At(timestamp) => (Some(timestamp.as_str()), None),
        InvitationExpiry::AfterDays(days) => (None, Some(i32::from(*days))),
    };
    sqlx::query(
        "INSERT INTO instance_invitations
             (id, code_hash, kind, email_address, normalized_email_address, note, created_by,
              expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7,
                 COALESCE($8::text::timestamptz, now() + make_interval(days => $9)))",
    )
    .bind(id)
    .bind(code.hash().as_slice())
    .bind(invitation.kind())
    .bind(invitation.email.as_ref().map(EmailAddress::as_str))
    .bind(invitation.email.as_ref().map(EmailAddress::normalized))
    .bind(&invitation.note)
    .bind(actor)
    .bind(expires_at)
    .bind(validity_days)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn find_invitation(
    executor: impl PgExecutor<'_>,
    id: Uuid,
) -> Result<Option<Invitation>, sqlx::Error> {
    let row: Option<InvitationRow> =
        sqlx::query_as(select_invitations!("instance_invitations.id = $1"))
            .bind(id)
            .fetch_optional(executor)
            .await?;
    Ok(row.map(Invitation::from))
}

pub(super) async fn list_invitations(
    pool: &PgPool,
    filter: InvitationFilter,
    before: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Invitation>, sqlx::Error> {
    let rows: Vec<InvitationRow> = sqlx::query_as(select_invitations!(
        "($1::text IS NULL OR current_status.value = $1)
             AND ($2::text IS NULL OR instance_invitations.kind = $2)
             AND ($3::uuid IS NULL OR instance_invitations.id < $3)
         ORDER BY instance_invitations.id DESC
         LIMIT $4"
    ))
    .bind(filter.status)
    .bind(filter.kind)
    .bind(before)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Invitation::from).collect())
}

pub(super) async fn lock_unverified_redeemer(
    connection: &mut PgConnection,
    invitation: Uuid,
) -> Result<Option<IdentityId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT users.id FROM users
         WHERE users.id = (
             SELECT redeemed_by FROM instance_invitations WHERE id = $1
         )
           AND users.verification_deadline IS NOT NULL
         FOR SHARE",
    )
    .bind(invitation)
    .fetch_optional(connection)
    .await
}

pub(super) async fn delete_invitation_admission(
    connection: &mut PgConnection,
    invitation: Uuid,
    account: IdentityId,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM instance_admissions WHERE invitation_id = $1 AND identity_id = $2",
    )
    .bind(invitation)
    .bind(account)
    .execute(connection)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn lock_invitation(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Option<InvitationStatus>, sqlx::Error> {
    sqlx::query("SELECT 1 FROM instance_invitations WHERE id = $1 FOR UPDATE")
        .bind(id)
        .execute(&mut *connection)
        .await?;
    sqlx::query_scalar(concat!(
        "SELECT ",
        invitation_status!(),
        " FROM instance_invitations WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(connection)
    .await
}

pub(super) async fn mark_invitation_revoked(
    connection: &mut PgConnection,
    id: Uuid,
    actor: Option<IdentityId>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE instance_invitations
         SET revoked_at = clock_timestamp(), revoked_by = $2,
             redeemed_at = NULL, redeemed_by = NULL
         WHERE id = $1",
    )
    .bind(id)
    .bind(actor)
    .execute(connection)
    .await?;
    Ok(())
}

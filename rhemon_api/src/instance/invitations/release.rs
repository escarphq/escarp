// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::PresentedInvitation;
use crate::accounts::IdentityId;

const PERSONAL_DATA_RETENTION: Duration = Duration::from_secs(30 * 24 * 3600);

pub(crate) async fn find_invitation_holder(
    connection: &mut PgConnection,
    presented: &PresentedInvitation,
) -> Result<Option<IdentityId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT redeemed_by FROM instance_invitations
         WHERE code_hash = $1 AND redeemed_by IS NOT NULL",
    )
    .bind(presented.code_hash())
    .fetch_optional(connection)
    .await
}

pub(crate) async fn lock_and_release_invitations(
    connection: &mut PgConnection,
    locked_registrations: &[Uuid],
    presented: Option<&PresentedInvitation>,
) -> Result<(), sqlx::Error> {
    let releasable: Vec<Uuid> = sqlx::query_scalar(
        "SELECT invitation_id FROM instance_admissions
         WHERE identity_id = ANY($1) AND invitation_id IS NOT NULL
         ORDER BY identity_id
         FOR UPDATE",
    )
    .bind(locked_registrations)
    .fetch_all(&mut *connection)
    .await?;
    sqlx::query(
        "SELECT 1 FROM instance_invitations
         WHERE redeemed_by = ANY($1) OR code_hash = $2
         ORDER BY id
         FOR UPDATE",
    )
    .bind(locked_registrations)
    .bind(presented.and_then(PresentedInvitation::code_hash))
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "UPDATE instance_invitations SET redeemed_at = NULL, redeemed_by = NULL
         WHERE id = ANY($1)
           AND redeemed_by = ANY($2)
           AND personal_data_erased_at IS NULL",
    )
    .bind(releasable)
    .bind(locked_registrations)
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn erase_invitation_personal_data(
    pool: &PgPool,
    batch_size: i64,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE instance_invitations
         SET email_address = NULL, normalized_email_address = NULL, note = NULL,
             personal_data_erased_at = now()
         WHERE id IN (
             SELECT id FROM instance_invitations
             WHERE (email_address IS NOT NULL OR note IS NOT NULL)
               AND CASE
                   WHEN redeemed_at IS NULL THEN LEAST(revoked_at, expires_at)
                   WHEN NOT EXISTS (
                       SELECT 1 FROM users
                       WHERE users.id = instance_invitations.redeemed_by
                         AND users.verification_deadline IS NOT NULL
                   ) THEN redeemed_at
               END <= now() - make_interval(secs => $1)
             ORDER BY id
             LIMIT $2
             FOR UPDATE SKIP LOCKED
         )",
    )
    .bind(PERSONAL_DATA_RETENTION.as_secs_f64())
    .bind(batch_size)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::{catalog::Badge, models::BadgeOrigin};
use crate::accounts::{IdentityId, IdentityKind};

macro_rules! utc_timestamp {
    ($column:literal) => {
        concat!(
            "to_char(",
            $column,
            " AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')"
        )
    };
}

#[derive(sqlx::FromRow)]
pub(super) struct HeldBadgeRow {
    pub(super) badge: String,
    pub(super) awarded_at: String,
    pub(super) expires_at: Option<String>,
    pub(super) featured: bool,
}

pub(super) async fn find_held_badges(
    executor: impl PgExecutor<'_>,
    identity: IdentityId,
) -> Result<Vec<HeldBadgeRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT badge, ",
        utc_timestamp!("awarded_at"),
        " AS awarded_at, ",
        utc_timestamp!("expires_at"),
        " AS expires_at, featured
         FROM identity_badges
         WHERE identity_id = $1
           AND ended_at IS NULL
           AND (expires_at IS NULL OR expires_at > now())"
    ))
    .bind(identity)
    .fetch_all(executor)
    .await
}

pub(super) async fn lock_identity(
    connection: &mut PgConnection,
    identity: IdentityId,
) -> Result<Option<IdentityKind>, sqlx::Error> {
    let kind: Option<String> =
        sqlx::query_scalar("SELECT kind FROM identities WHERE id = $1 FOR NO KEY UPDATE")
            .bind(identity)
            .fetch_optional(connection)
            .await?;
    Ok(kind.as_deref().and_then(IdentityKind::parse))
}

pub(super) async fn find_current_award_is_active(
    connection: &mut PgConnection,
    identity: IdentityId,
    badge: Badge,
) -> Result<Option<bool>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT expires_at IS NULL OR expires_at > now()
         FROM identity_badges
         WHERE identity_id = $1 AND badge = $2 AND ended_at IS NULL",
    )
    .bind(identity)
    .bind(badge.key())
    .fetch_optional(connection)
    .await
}

pub(super) async fn supersede_current_award(
    connection: &mut PgConnection,
    identity: IdentityId,
    badge: Badge,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE identity_badges
         SET ended_at = now(), end_reason = 'superseded', featured = false
         WHERE identity_id = $1 AND badge = $2 AND ended_at IS NULL",
    )
    .bind(identity)
    .bind(badge.key())
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) struct NewAwardRow<'a> {
    pub(super) identity: IdentityId,
    pub(super) badge: Badge,
    pub(super) origin: BadgeOrigin,
    pub(super) valid_for: Option<Duration>,
    pub(super) note: Option<&'a str>,
}

pub(super) async fn insert_award(
    connection: &mut PgConnection,
    award: NewAwardRow<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO identity_badges
             (id, identity_id, badge, origin, awarded_by, note, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, now() + make_interval(secs => $7))",
    )
    .bind(Uuid::now_v7())
    .bind(award.identity)
    .bind(award.badge.key())
    .bind(award.origin.as_str())
    .bind(award.origin.awarded_by())
    .bind(award.note)
    .bind(award.valid_for.map(|validity| validity.as_secs_f64()))
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn revoke_current_award(
    connection: &mut PgConnection,
    identity: IdentityId,
    badge: Badge,
    revoked_by: IdentityId,
    note: &str,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE identity_badges
         SET ended_at = now(), end_reason = 'revoked', ended_by = $3, end_note = $4,
             featured = false
         WHERE identity_id = $1 AND badge = $2 AND ended_at IS NULL",
    )
    .bind(identity)
    .bind(badge.key())
    .bind(revoked_by)
    .bind(note)
    .execute(connection)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn set_featured_badges(
    connection: &mut PgConnection,
    identity: IdentityId,
    featured: &[&str],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE identity_badges
         SET featured = badge = ANY($2)
         WHERE identity_id = $1 AND ended_at IS NULL",
    )
    .bind(identity)
    .bind(featured)
    .execute(connection)
    .await?;
    Ok(())
}

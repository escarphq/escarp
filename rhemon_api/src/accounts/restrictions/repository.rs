// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use super::models::{OwnRestriction, Restriction, RestrictionState};
use crate::{
    accounts::IdentityId,
    moderation::{ActorReference, ModerationNotice, utc_timestamp},
};

const CONTRIBUTIONS_LOCK_NAMESPACE: i32 = 0x7265_7374;

macro_rules! restriction_is_active {
    () => {
        "(account_restrictions.ended_at IS NULL
          AND (account_restrictions.expires_at IS NULL
               OR account_restrictions.expires_at > now()))"
    };
}

pub(crate) use restriction_is_active;

macro_rules! select_restrictions {
    ($condition:expr) => {
        concat!(
            "SELECT account_restrictions.id, account_restrictions.identity_id,
                    targets.username AS identity_username,
                    account_restrictions.reason, account_restrictions.internal_note,
                    account_restrictions.created_by, creators.username AS created_by_username, ",
            utc_timestamp!("account_restrictions.created_at"),
            " AS created_at, ",
            utc_timestamp!("account_restrictions.expires_at"),
            " AS expires_at, ",
            utc_timestamp!(
                "COALESCE(
                     account_restrictions.ended_at,
                     CASE WHEN account_restrictions.expires_at <= now()
                         THEN account_restrictions.expires_at END
                 )"
            ),
            " AS ended_at,
                    account_restrictions.ended_by, enders.username AS ended_by_username,
                    account_restrictions.end_note, ",
            restriction_is_active!(),
            " AS active
             FROM account_restrictions
             JOIN identities AS targets ON targets.id = account_restrictions.identity_id
             LEFT JOIN identities AS creators ON creators.id = account_restrictions.created_by
             LEFT JOIN identities AS enders ON enders.id = account_restrictions.ended_by
             WHERE ",
            $condition
        )
    };
}

#[derive(sqlx::FromRow)]
struct RestrictionRow {
    id: Uuid,
    identity_id: Uuid,
    identity_username: String,
    reason: String,
    internal_note: Option<String>,
    created_by: Uuid,
    created_by_username: Option<String>,
    created_at: String,
    expires_at: Option<String>,
    ended_at: Option<String>,
    ended_by: Option<Uuid>,
    ended_by_username: Option<String>,
    end_note: Option<String>,
    active: bool,
}

impl From<RestrictionRow> for Restriction {
    fn from(row: RestrictionRow) -> Self {
        let state = if row.active {
            RestrictionState::Active
        } else if row.ended_by.is_some() {
            RestrictionState::Lifted
        } else {
            RestrictionState::Expired
        };
        Self {
            id: row.id,
            identity: ActorReference {
                id: row.identity_id,
                username: row.identity_username,
            },
            reason: row.reason,
            internal_note: row.internal_note,
            created_by: ActorReference::from_columns(Some(row.created_by), row.created_by_username),
            created_at: row.created_at,
            expires_at: row.expires_at,
            ended_at: row.ended_at,
            ended_by: ActorReference::from_columns(row.ended_by, row.ended_by_username),
            end_note: row.end_note,
            state,
        }
    }
}

pub(super) async fn share_contributions_lock(
    connection: &mut PgConnection,
    identity: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock_shared($1, $2)")
        .bind(CONTRIBUTIONS_LOCK_NAMESPACE)
        .bind(contributions_lock_key(identity))
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn lock_contributions(
    connection: &mut PgConnection,
    identity: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
        .bind(CONTRIBUTIONS_LOCK_NAMESPACE)
        .bind(contributions_lock_key(identity))
        .execute(connection)
        .await?;
    Ok(())
}

fn contributions_lock_key(identity: IdentityId) -> i32 {
    let (high, low) = identity.as_uuid().as_u64_pair();
    let folded = high ^ low;
    (folded ^ (folded >> 32)) as i32
}

pub(super) async fn find_active_restriction(
    executor: impl PgExecutor<'_>,
    identity: IdentityId,
) -> Result<Option<OwnRestriction>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT id, reason, ",
        utc_timestamp!("created_at"),
        " AS created_at, ",
        utc_timestamp!("expires_at"),
        " AS expires_at
         FROM account_restrictions
         WHERE identity_id = $1 AND ",
        restriction_is_active!()
    ))
    .bind(identity)
    .fetch_optional(executor)
    .await
}

pub(super) async fn close_expired_restriction(
    connection: &mut PgConnection,
    identity: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE account_restrictions SET ended_at = expires_at
         WHERE identity_id = $1 AND ended_at IS NULL AND expires_at <= now()",
    )
    .bind(identity)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn insert_restriction(
    connection: &mut PgConnection,
    id: Uuid,
    identity: IdentityId,
    notice: &ModerationNotice,
    actor: IdentityId,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO account_restrictions
             (id, identity_id, reason, internal_note, created_by, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6::text::timestamptz)
         ON CONFLICT (identity_id) WHERE ended_at IS NULL DO NOTHING",
    )
    .bind(id)
    .bind(identity)
    .bind(&notice.reason)
    .bind(&notice.internal_note)
    .bind(actor)
    .bind(notice.expires_at())
    .execute(connection)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn end_restriction(
    connection: &mut PgConnection,
    id: Uuid,
    actor: IdentityId,
    note: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(concat!(
        "UPDATE account_restrictions
         SET ended_at = clock_timestamp(), ended_by = $2, end_note = $3
         WHERE id = $1 AND ",
        restriction_is_active!()
    ))
    .bind(id)
    .bind(actor)
    .bind(note)
    .execute(connection)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn find_restricted_identity(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Option<IdentityId>, sqlx::Error> {
    sqlx::query_scalar("SELECT identity_id FROM account_restrictions WHERE id = $1")
        .bind(id)
        .fetch_optional(connection)
        .await
}

pub(super) async fn read_restriction(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Restriction, sqlx::Error> {
    let row: RestrictionRow = sqlx::query_as(select_restrictions!("account_restrictions.id = $1"))
        .bind(id)
        .fetch_one(connection)
        .await?;
    Ok(row.into())
}

pub(super) async fn list_identity_restrictions(
    pool: &PgPool,
    identity: IdentityId,
    before: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Restriction>, sqlx::Error> {
    let rows: Vec<RestrictionRow> = sqlx::query_as(select_restrictions!(
        "account_restrictions.identity_id = $1
             AND ($2::uuid IS NULL OR account_restrictions.id < $2)
         ORDER BY account_restrictions.id DESC
         LIMIT $3"
    ))
    .bind(identity)
    .bind(before)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Restriction::from).collect())
}

pub(super) async fn list_restrictions(
    pool: &PgPool,
    active_only: bool,
    before: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Restriction>, sqlx::Error> {
    let rows: Vec<RestrictionRow> = sqlx::query_as(select_restrictions!(concat!(
        "(NOT $1 OR ",
        restriction_is_active!(),
        ")
             AND ($2::uuid IS NULL OR account_restrictions.id < $2)
         ORDER BY account_restrictions.id DESC
         LIMIT $3"
    )))
    .bind(active_only)
    .bind(before)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Restriction::from).collect())
}

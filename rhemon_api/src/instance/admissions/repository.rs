// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use super::models::{
    AccountSelector, Admission, AdmissionFilter, AdmissionSource, AdmissionSummary, PendingAccount,
    SelectedAccount,
};
use crate::{
    accounts::{IdentityId, restriction_is_active},
    moderation::{ActorReference, utc_timestamp},
    pagination::TimestampCursor,
};

macro_rules! select_admissions {
    ($condition:expr) => {
        concat!(
            "SELECT admissions.identity_id, accounts.username, admissions.source,
                    admissions.invitation_id, admissions.granted_by,
                    granters.username AS granted_by_username, ",
            utc_timestamp!("admissions.granted_at"),
            " AS granted_at,
                    (extract(epoch FROM admissions.granted_at) * 1000000)::int8
                        AS granted_at_micros
             FROM instance_admissions AS admissions
             JOIN identities AS accounts ON accounts.id = admissions.identity_id
             LEFT JOIN identities AS granters ON granters.id = admissions.granted_by
             WHERE ",
            $condition
        )
    };
}

#[derive(sqlx::FromRow)]
struct AdmissionRow {
    identity_id: Uuid,
    username: String,
    source: String,
    invitation_id: Option<Uuid>,
    granted_by: Option<Uuid>,
    granted_by_username: Option<String>,
    granted_at: String,
    granted_at_micros: i64,
}

impl From<AdmissionRow> for Admission {
    fn from(row: AdmissionRow) -> Self {
        Self {
            account: ActorReference {
                id: row.identity_id,
                username: row.username,
            },
            source: row.source,
            invitation_id: row.invitation_id,
            granted_by: ActorReference::from_columns(row.granted_by, row.granted_by_username),
            granted_at: row.granted_at,
            granted_at_micros: row.granted_at_micros,
        }
    }
}

pub(crate) async fn is_admitted(
    executor: impl PgExecutor<'_>,
    identity: IdentityId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM instance_admissions WHERE identity_id = $1)")
        .bind(identity)
        .fetch_one(executor)
        .await
}

pub(crate) async fn insert_admission(
    connection: &mut PgConnection,
    identity: IdentityId,
    source: AdmissionSource,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO instance_admissions (identity_id, source, invitation_id, granted_by)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (identity_id) DO NOTHING",
    )
    .bind(identity)
    .bind(source.key())
    .bind(source.invitation())
    .bind(source.granted_by())
    .execute(connection)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn admit_next_verified_users(
    connection: &mut PgConnection,
    after: Option<IdentityId>,
    limit: i64,
) -> Result<Vec<IdentityId>, sqlx::Error> {
    sqlx::query_scalar(
        "WITH admitted AS (
             INSERT INTO instance_admissions (identity_id, source)
             SELECT users.id, $3
             FROM users
             WHERE users.verification_deadline IS NULL
               AND ($1::uuid IS NULL OR users.id > $1)
               AND NOT EXISTS (
                   SELECT 1 FROM instance_admissions
                   WHERE instance_admissions.identity_id = users.id
               )
             ORDER BY users.id
             LIMIT $2
             ON CONFLICT (identity_id) DO NOTHING
             RETURNING identity_id
         )
         SELECT identity_id FROM admitted ORDER BY identity_id",
    )
    .bind(after)
    .bind(limit)
    .bind(AdmissionSource::CommandLine.key())
    .fetch_all(connection)
    .await
}

pub(super) async fn delete_admission(
    connection: &mut PgConnection,
    identity: IdentityId,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("DELETE FROM instance_admissions WHERE identity_id = $1 RETURNING source")
        .bind(identity)
        .fetch_optional(connection)
        .await
}

pub(super) async fn find_account(
    connection: &mut PgConnection,
    selector: &AccountSelector,
) -> Result<Option<SelectedAccount>, sqlx::Error> {
    let (id, username) = match selector {
        AccountSelector::Id(id) => (Some(id), None),
        AccountSelector::Username(username) => (None, Some(username.as_str())),
    };
    sqlx::query_as(
        "SELECT identities.id,
                (users.id IS NOT NULL AND users.verification_deadline IS NULL)
                    AS is_verified_user
         FROM identities
         LEFT JOIN users ON users.id = identities.id
         WHERE identities.id = $1 OR identities.username = $2",
    )
    .bind(id)
    .bind(username)
    .fetch_optional(connection)
    .await
}

pub(super) async fn list_pending_accounts(
    pool: &PgPool,
    username_prefix: Option<&str>,
    before: Option<TimestampCursor>,
    limit: i64,
) -> Result<Vec<PendingAccount>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT identities.id, identities.username,
                COALESCE(profiles.display_name, identities.username) AS display_name, ",
        utc_timestamp!("users.created_at"),
        " AS registered_at,
                (extract(epoch FROM users.created_at) * 1000000)::int8 AS registered_at_micros,
                (SELECT ",
        utc_timestamp!("min(user_emails.verified_at)"),
        "        FROM user_emails WHERE user_emails.user_id = users.id) AS verified_at,
                EXISTS (
                    SELECT 1 FROM account_restrictions
                    WHERE account_restrictions.identity_id = users.id AND ",
        restriction_is_active!(),
        "       ) AS restricted
         FROM users
         JOIN identities ON identities.id = users.id
         LEFT JOIN profiles ON profiles.identity_id = users.id
         WHERE users.verification_deadline IS NULL
           AND NOT EXISTS (
               SELECT 1 FROM instance_admissions WHERE instance_admissions.identity_id = users.id
           )
           AND ($1::text IS NULL OR starts_with(identities.username, $1))
           AND (users.created_at, users.id) < (
               COALESCE('epoch'::timestamptz + $2 * interval '1 microsecond', 'infinity'),
               $3
           )
         ORDER BY users.created_at DESC, users.id DESC
         LIMIT $4"
    ))
    .bind(username_prefix)
    .bind(before.map(|cursor| cursor.micros))
    .bind(before.map_or(Uuid::max(), |cursor| cursor.id))
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub(super) async fn summarize_admissions(pool: &PgPool) -> Result<AdmissionSummary, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE admitted) AS admitted,
                count(*) FILTER (WHERE NOT admitted) AS waiting
         FROM (
             SELECT EXISTS (
                        SELECT 1 FROM instance_admissions
                        WHERE instance_admissions.identity_id = users.id
                    ) AS admitted
             FROM users
             WHERE users.verification_deadline IS NULL
         ) AS accounts",
    )
    .fetch_one(pool)
    .await
}

pub(super) async fn find_admission(
    executor: impl PgExecutor<'_>,
    identity: IdentityId,
) -> Result<Option<Admission>, sqlx::Error> {
    let row: Option<AdmissionRow> =
        sqlx::query_as(select_admissions!("admissions.identity_id = $1"))
            .bind(identity)
            .fetch_optional(executor)
            .await?;
    Ok(row.map(Admission::from))
}

pub(super) async fn list_admissions(
    pool: &PgPool,
    filter: &AdmissionFilter,
    before: Option<TimestampCursor>,
    limit: i64,
) -> Result<Vec<Admission>, sqlx::Error> {
    let rows: Vec<AdmissionRow> = sqlx::query_as(select_admissions!(
        "($1::text IS NULL OR starts_with(accounts.username, $1))
             AND ($2::text IS NULL OR admissions.source = $2)
             AND (admissions.granted_at, admissions.identity_id) < (
                 COALESCE('epoch'::timestamptz + $3 * interval '1 microsecond', 'infinity'),
                 $4
             )
         ORDER BY admissions.granted_at DESC, admissions.identity_id DESC
         LIMIT $5"
    ))
    .bind(&filter.username_prefix)
    .bind(filter.source)
    .bind(before.map(|cursor| cursor.micros))
    .bind(before.map_or(Uuid::max(), |cursor| cursor.id))
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Admission::from).collect())
}

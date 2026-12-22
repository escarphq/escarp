// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::{IdentityId, IdentityKind, Username};
use crate::database::violated_unique_constraint;

const USERNAME_UNIQUE_CONSTRAINT: &str = "identities_username_key";

#[derive(Debug, thiserror::Error)]
pub(crate) enum InsertIdentityError {
    #[error("username is already taken")]
    UsernameTaken,
    #[error(transparent)]
    Database(sqlx::Error),
}

pub(crate) async fn insert_identity(
    connection: &mut PgConnection,
    id: IdentityId,
    kind: IdentityKind,
    username: &Username,
) -> Result<(), InsertIdentityError> {
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(kind.as_str())
        .bind(username.as_str())
        .execute(connection)
        .await
        .map_err(|error| match violated_unique_constraint(&error) {
            Some(USERNAME_UNIQUE_CONSTRAINT) => InsertIdentityError::UsernameTaken,
            _ => InsertIdentityError::Database(error),
        })?;
    Ok(())
}

pub(crate) async fn find_active_identity(
    executor: impl PgExecutor<'_>,
    id: Uuid,
) -> Result<Option<IdentityId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT identities.id
         FROM identities
         LEFT JOIN users ON users.id = identities.id
         WHERE identities.id = $1
           AND (identities.kind = 'bot'
                OR (identities.kind = 'user'
                    AND users.id IS NOT NULL
                    AND users.verification_deadline IS NULL))",
    )
    .bind(id)
    .fetch_optional(executor)
    .await
}

pub(crate) async fn find_active_identity_by_username(
    executor: impl PgExecutor<'_>,
    username: &Username,
) -> Result<Option<IdentityId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT identities.id
         FROM identities
         LEFT JOIN users ON users.id = identities.id
         WHERE identities.username = $1
           AND (identities.kind = 'bot'
                OR (identities.kind = 'user'
                    AND users.id IS NOT NULL
                    AND users.verification_deadline IS NULL))",
    )
    .bind(username.as_str())
    .fetch_optional(executor)
    .await
}

pub(crate) async fn find_identity(
    executor: impl PgExecutor<'_>,
    id: Uuid,
) -> Result<Option<IdentityId>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM identities WHERE id = $1")
        .bind(id)
        .fetch_optional(executor)
        .await
}

pub(crate) async fn find_verified_user(
    executor: impl PgExecutor<'_>,
    id: Uuid,
) -> Result<Option<IdentityId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT identities.id
         FROM identities
         JOIN users ON users.id = identities.id
         WHERE identities.id = $1
           AND identities.kind = 'user'
           AND users.verification_deadline IS NULL",
    )
    .bind(id)
    .fetch_optional(executor)
    .await
}

pub(crate) async fn find_verified_user_by_username(
    executor: impl PgExecutor<'_>,
    username: &Username,
) -> Result<Option<IdentityId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT identities.id
         FROM identities
         JOIN users ON users.id = identities.id
         WHERE identities.username = $1 AND users.verification_deadline IS NULL",
    )
    .bind(username.as_str())
    .fetch_optional(executor)
    .await
}

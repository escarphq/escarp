// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgPool};

use super::{login::LoginIdentifier, password::PasswordHash};
use crate::accounts::IdentityId;

pub(super) async fn insert_password_credential(
    connection: &mut PgConnection,
    user_id: IdentityId,
    password_hash: &PasswordHash,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO password_credentials (user_id, password_hash) VALUES ($1, $2)")
        .bind(user_id)
        .bind(password_hash.as_str())
        .execute(connection)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub(super) struct LoginCredential {
    pub(super) user_id: IdentityId,
    pub(super) password_hash: String,
    pub(super) verified: bool,
}

pub(super) async fn find_login_credential(
    pool: &PgPool,
    identifier: &LoginIdentifier,
) -> Result<Option<LoginCredential>, sqlx::Error> {
    match identifier {
        LoginIdentifier::Username(username) => {
            sqlx::query_as(
                "SELECT users.id AS user_id, password_credentials.password_hash,
                        users.verification_deadline IS NULL AND EXISTS (
                            SELECT 1 FROM user_emails
                            WHERE user_emails.user_id = users.id
                              AND user_emails.verified_at IS NOT NULL
                        ) AS verified
                 FROM identities
                 JOIN users ON users.id = identities.id
                 JOIN password_credentials ON password_credentials.user_id = users.id
                 WHERE identities.username = $1",
            )
            .bind(username.as_str())
            .fetch_optional(pool)
            .await
        }
        LoginIdentifier::Email(email) => {
            sqlx::query_as(
                "SELECT users.id AS user_id, password_credentials.password_hash,
                        users.verification_deadline IS NULL AS verified
                 FROM user_emails
                 JOIN users ON users.id = user_emails.user_id
                 JOIN password_credentials ON password_credentials.user_id = users.id
                 WHERE user_emails.normalized_address = $1
                   AND user_emails.verified_at IS NOT NULL",
            )
            .bind(email.normalized())
            .fetch_optional(pool)
            .await
        }
    }
}

pub(super) async fn find_password_hash(
    pool: &PgPool,
    user_id: IdentityId,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT password_hash FROM password_credentials WHERE user_id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

pub(super) async fn lock_user(
    connection: &mut PgConnection,
    user_id: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_optional(connection)
        .await?;
    Ok(())
}

pub(super) async fn replace_password_hash(
    connection: &mut PgConnection,
    user_id: IdentityId,
    current_hash: &str,
    new_hash: &PasswordHash,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE password_credentials
         SET password_hash = $3, updated_at = now()
         WHERE user_id = $1 AND password_hash = $2",
    )
    .bind(user_id)
    .bind(current_hash)
    .bind(new_hash.as_str())
    .execute(connection)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn set_password_hash(
    connection: &mut PgConnection,
    user_id: IdentityId,
    new_hash: &PasswordHash,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE password_credentials
         SET password_hash = $2, updated_at = now()
         WHERE user_id = $1",
    )
    .bind(user_id)
    .bind(new_hash.as_str())
    .execute(connection)
    .await?;
    Ok(result.rows_affected() == 1)
}

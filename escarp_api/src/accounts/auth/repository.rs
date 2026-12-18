// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::PgConnection;

use super::password::PasswordHash;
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

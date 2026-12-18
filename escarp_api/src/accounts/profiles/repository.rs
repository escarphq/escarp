// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgPool};

use super::{DisplayName, PublicProfile};
use crate::accounts::{IdentityId, Username};

pub(crate) async fn insert_profile(
    connection: &mut PgConnection,
    identity_id: IdentityId,
    display_name: &DisplayName,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO profiles (identity_id, display_name) VALUES ($1, $2)")
        .bind(identity_id)
        .bind(display_name.as_str())
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn find_public_profile_by_username(
    pool: &PgPool,
    username: &Username,
) -> Result<Option<PublicProfile>, sqlx::Error> {
    sqlx::query_as(
        "SELECT identities.id, identities.username, profiles.display_name
         FROM identities
         JOIN profiles ON profiles.identity_id = identities.id
         WHERE identities.username = $1",
    )
    .bind(username.as_str())
    .fetch_optional(pool)
    .await
}

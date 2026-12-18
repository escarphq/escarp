// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgPool};

use super::{
    Biography, DisplayName, PublicProfile,
    models::{OwnProfile, PublicUserRow},
};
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

pub(super) async fn find_own_profile(
    pool: &PgPool,
    identity_id: IdentityId,
) -> Result<Option<OwnProfile>, sqlx::Error> {
    sqlx::query_as("SELECT display_name, biography FROM profiles WHERE identity_id = $1")
        .bind(identity_id)
        .fetch_optional(pool)
        .await
}

pub(super) async fn update_profile(
    pool: &PgPool,
    identity_id: IdentityId,
    display_name: Option<&DisplayName>,
    biography: Option<&Biography>,
) -> Result<Option<OwnProfile>, sqlx::Error> {
    sqlx::query_as(
        "UPDATE profiles
         SET display_name = COALESCE($2, display_name),
             biography = COALESCE($3, biography),
             updated_at = now()
         WHERE identity_id = $1
         RETURNING display_name, biography",
    )
    .bind(identity_id)
    .bind(display_name.map(DisplayName::as_str))
    .bind(biography.map(Biography::as_str))
    .fetch_optional(pool)
    .await
}

pub(super) async fn find_public_user(
    pool: &PgPool,
    username: &Username,
) -> Result<Option<PublicUserRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT identities.id, identities.username, identities.kind,
                COALESCE(profiles.display_name, identities.username) AS display_name,
                COALESCE(profiles.biography, '') AS biography,
                to_char(identities.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS registered_at
         FROM identities
         LEFT JOIN profiles ON profiles.identity_id = identities.id
         LEFT JOIN users ON users.id = identities.id
         WHERE identities.username = $1
           AND (identities.kind = 'bot'
                OR (identities.kind = 'user' AND users.verification_deadline IS NULL))",
    )
    .bind(username.as_str())
    .fetch_optional(pool)
    .await
}

// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgPool};

use super::{
    Biography, DisplayName, PublicProfile,
    models::{LockedProfile, OwnProfileRow, PublicUserRow},
    service::ProfileChanges,
};
use crate::accounts::{IdentityId, Username};

macro_rules! identity_is_visible {
    () => {
        "(identities.kind = 'bot'
              OR (identities.kind = 'user'
                  AND users.id IS NOT NULL
                  AND users.verification_deadline IS NULL))"
    };
}
pub(super) use identity_is_visible;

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
    connection: &mut PgConnection,
    identity_id: IdentityId,
) -> Result<Option<OwnProfileRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT identities.id, identities.username, profiles.display_name, profiles.biography,
                profiles.avatar_media_id, profiles.version
         FROM profiles
         JOIN identities ON identities.id = profiles.identity_id
         WHERE profiles.identity_id = $1",
    )
    .bind(identity_id)
    .fetch_optional(connection)
    .await
}

pub(super) async fn lock_profile(
    connection: &mut PgConnection,
    identity_id: IdentityId,
) -> Result<Option<LockedProfile>, sqlx::Error> {
    sqlx::query_as(
        "SELECT version, avatar_media_id AS avatar
         FROM profiles
         WHERE identity_id = $1
         FOR NO KEY UPDATE",
    )
    .bind(identity_id)
    .fetch_optional(connection)
    .await
}

pub(super) async fn update_profile(
    connection: &mut PgConnection,
    identity_id: IdentityId,
    changes: &ProfileChanges,
) -> Result<OwnProfileRow, sqlx::Error> {
    sqlx::query_as(
        "UPDATE profiles
         SET display_name = COALESCE($2, profiles.display_name),
             biography = COALESCE($3, profiles.biography),
             avatar_media_id = CASE WHEN $4 THEN $5 ELSE profiles.avatar_media_id END,
             version = profiles.version + 1,
             updated_at = clock_timestamp()
         FROM identities
         WHERE profiles.identity_id = $1 AND identities.id = profiles.identity_id
         RETURNING identities.id, identities.username, profiles.display_name, profiles.biography,
                   profiles.avatar_media_id, profiles.version",
    )
    .bind(identity_id)
    .bind(changes.display_name.as_ref().map(DisplayName::as_str))
    .bind(changes.biography.as_ref().map(Biography::as_str))
    .bind(changes.avatar.is_some())
    .bind(changes.avatar.flatten())
    .fetch_one(connection)
    .await
}

pub(super) async fn find_public_user(
    connection: &mut PgConnection,
    username: &Username,
) -> Result<Option<PublicUserRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT identities.id, identities.username, identities.kind,
                COALESCE(profiles.display_name, identities.username) AS display_name,
                COALESCE(profiles.biography, '') AS biography,
                profiles.avatar_media_id,
                to_char(identities.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS registered_at
         FROM identities
         LEFT JOIN profiles ON profiles.identity_id = identities.id
         LEFT JOIN users ON users.id = identities.id
         WHERE identities.username = $1
           AND ",
        identity_is_visible!()
    ))
    .bind(username.as_str())
    .fetch_optional(connection)
    .await
}

// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::PgConnection;
use uuid::Uuid;

use super::LanguageAddressChangeId;
use crate::{accounts::IdentityId, articles::ArticleId};

#[derive(sqlx::FromRow)]
pub(super) struct LanguageAddressChangeRow {
    pub(super) id: LanguageAddressChangeId,
    pub(super) previous_language: String,
    pub(super) previous_slug: Option<String>,
    pub(super) language: String,
    pub(super) slug: Option<String>,
    pub(super) reason: Option<String>,
    pub(super) actor_id: IdentityId,
    pub(super) actor_username: String,
    pub(super) created_at: String,
}

pub(super) async fn list_language_address_changes(
    connection: &mut PgConnection,
    article: ArticleId,
    before: Option<LanguageAddressChangeId>,
    limit: i64,
) -> Result<Vec<LanguageAddressChangeRow>, sqlx::Error> {
    sqlx::query_as(
        "WITH language_changes_without_address AS (
             SELECT id, previous_language, language, actor_id, created_at
             FROM article_language_changes
             WHERE article_id = $1
             ORDER BY id DESC
             OFFSET (
                 SELECT count(*) FROM article_address_changes
                 WHERE article_id = $1 AND language <> previous_language
             )
         ),
         changes AS (
             SELECT id, previous_language, previous_slug, language, slug, reason, actor_id,
                    created_at
             FROM article_address_changes
             WHERE article_id = $1
             UNION ALL
             SELECT id, previous_language, NULL, language, NULL, NULL, actor_id, created_at
             FROM language_changes_without_address
         )
         SELECT changes.id, changes.previous_language, changes.previous_slug, changes.language,
                changes.slug, changes.reason, changes.actor_id,
                identities.username AS actor_username,
                to_char(changes.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS created_at
         FROM changes
         JOIN identities ON identities.id = changes.actor_id
         WHERE changes.id < $2
         ORDER BY changes.id DESC
         LIMIT $3",
    )
    .bind(article)
    .bind(before.map_or(Uuid::max(), |change| change.as_uuid()))
    .bind(limit)
    .fetch_all(connection)
    .await
}

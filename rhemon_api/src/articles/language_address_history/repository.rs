// SPDX-License-Identifier: AGPL-3.0-only

use serde::Deserialize;
use sqlx::{PgConnection, types::Json};
use uuid::Uuid;

use super::LanguageAddressChangeId;
use crate::{accounts::IdentityId, articles::ArticleId};

#[derive(sqlx::FromRow)]
pub(super) struct LanguageAddressChangeRow {
    pub(super) id: LanguageAddressChangeId,
    pub(super) address: Option<Json<AddressEventRow>>,
    pub(super) translation: Option<Json<TranslationEventRow>>,
    pub(super) text_kind: Option<Json<TextKindEventRow>>,
    pub(super) actor_id: Option<IdentityId>,
    pub(super) actor_username: Option<String>,
    pub(super) actor_kind: Option<String>,
    pub(super) created_at: String,
}

#[derive(Deserialize)]
pub(super) struct AddressEventRow {
    pub(super) previous_language: String,
    pub(super) previous_address_id: Option<Uuid>,
    pub(super) previous_slug: Option<String>,
    pub(super) language: String,
    pub(super) address_id: Option<Uuid>,
    pub(super) slug: Option<String>,
    pub(super) reason: Option<String>,
    pub(super) reason_redacted: bool,
}

#[derive(Deserialize)]
pub(super) struct TextKindEventRow {
    pub(super) previous_text_kind: String,
    pub(super) text_kind: String,
    pub(super) after_revision_id: Uuid,
}

#[derive(Deserialize)]
pub(super) struct TranslationEventRow {
    pub(super) action: String,
    pub(super) article: TranslatedArticleRow,
    pub(super) linked_article: Option<TranslatedArticleRow>,
}

#[derive(Deserialize)]
pub(super) struct TranslatedArticleRow {
    id: Uuid,
    pub(super) language: String,
    pub(super) slug: String,
    pub(super) title: String,
}

impl TranslatedArticleRow {
    pub(super) fn article_id(&self) -> ArticleId {
        ArticleId::from(self.id)
    }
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
         translation_groups AS (
             SELECT group_id FROM article_translation_changes WHERE article_id = $1
             UNION
             SELECT group_id FROM article_translation_changes WHERE linked_article_id = $1
         ),
         changes AS (
             SELECT article_address_changes.id, 'address' AS kind,
                    article_address_changes.previous_language,
                    previous_address.id AS previous_address_id,
                    CASE WHEN previous_address.redacted_at IS NULL
                        THEN article_address_changes.previous_slug END AS previous_slug,
                    article_address_changes.language,
                    address.id AS address_id,
                    CASE WHEN address.redacted_at IS NULL
                        THEN article_address_changes.slug END AS slug,
                    article_address_changes.reason,
                    article_address_changes.reason_redacted,
                    NULL::uuid AS article_id, NULL::uuid AS linked_article_id,
                    NULL::text AS previous_text_kind, NULL::text AS text_kind,
                    NULL::uuid AS after_revision_id,
                    article_address_changes.actor_id, article_address_changes.created_at
             FROM article_address_changes
             JOIN article_addresses AS previous_address
                 ON previous_address.article_id = article_address_changes.article_id
                AND previous_address.language = article_address_changes.previous_language
                AND previous_address.slug = article_address_changes.previous_slug
             JOIN article_addresses AS address
                 ON address.article_id = article_address_changes.article_id
                AND address.language = article_address_changes.language
                AND address.slug = article_address_changes.slug
             WHERE article_address_changes.article_id = $1
             UNION ALL
             SELECT id, 'address', previous_language, NULL, NULL, language, NULL, NULL, NULL,
                    false, NULL, NULL, NULL, NULL, NULL, actor_id, created_at
             FROM language_changes_without_address
             UNION ALL
             SELECT id, action, NULL, NULL, NULL, NULL, NULL, NULL, NULL, false, article_id,
                    linked_article_id, NULL, NULL, NULL, actor_id, created_at
             FROM article_translation_changes
             WHERE group_id IN (SELECT group_id FROM translation_groups)
             UNION ALL
             SELECT id, 'text_kind', NULL, NULL, NULL, NULL, NULL, NULL, NULL, false, NULL,
                    NULL, previous_text_kind, text_kind, after_revision_id, actor_id,
                    created_at
             FROM article_text_kind_changes
             WHERE article_id = $1
         ),
         page AS (
             SELECT * FROM changes WHERE id < $2 ORDER BY id DESC LIMIT $3
         )
         SELECT page.id,
                CASE WHEN page.kind = 'address' THEN jsonb_build_object(
                    'previous_language', page.previous_language,
                    'previous_address_id', page.previous_address_id,
                    'previous_slug', page.previous_slug,
                    'language', page.language,
                    'address_id', page.address_id,
                    'slug', page.slug,
                    'reason', page.reason,
                    'reason_redacted', page.reason_redacted
                ) END AS address,
                CASE WHEN page.kind NOT IN ('address', 'text_kind') THEN jsonb_build_object(
                    'action', page.kind,
                    'article', jsonb_build_object(
                        'id', articles.id,
                        'language', articles.language,
                        'slug', articles.slug,
                        'title', articles.title
                    ),
                    'linked_article',
                    CASE WHEN linked_articles.id IS NOT NULL THEN jsonb_build_object(
                        'id', linked_articles.id,
                        'language', linked_articles.language,
                        'slug', linked_articles.slug,
                        'title', linked_articles.title
                    ) END
                ) END AS translation,
                CASE WHEN page.kind = 'text_kind' THEN jsonb_build_object(
                    'previous_text_kind', page.previous_text_kind,
                    'text_kind', page.text_kind,
                    'after_revision_id', page.after_revision_id
                ) END AS text_kind,
                page.actor_id,
                identities.username AS actor_username,
                identities.kind AS actor_kind,
                to_char(page.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS created_at
         FROM page
         LEFT JOIN identities ON identities.id = page.actor_id
         LEFT JOIN articles ON articles.id = page.article_id
         LEFT JOIN articles AS linked_articles ON linked_articles.id = page.linked_article_id
         ORDER BY page.id DESC",
    )
    .bind(article)
    .bind(before.map_or(Uuid::max(), |change| change.as_uuid()))
    .bind(limit)
    .fetch_all(connection)
    .await
}

// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgConnection;
use uuid::Uuid;

use super::{AddressChangeReason, ArticleAddressChangeId};
use crate::{
    accounts::IdentityId,
    articles::{ArticleId, ArticleLookup, repository::LookupKeys},
    content_language::ContentLanguage,
};

#[derive(sqlx::FromRow)]
pub(super) struct ArticleAddressRow {
    pub(super) id: ArticleId,
    pub(super) language: String,
    pub(super) slug: String,
    pub(super) translation_group_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
pub(super) struct AddressOwner {
    pub(super) article_id: ArticleId,
    pub(super) redacted: bool,
}

#[derive(sqlx::FromRow)]
pub(super) struct AddressUsage {
    pub(super) count: i64,
    pub(super) reset_seconds: Option<f64>,
}

#[derive(sqlx::FromRow)]
pub(super) struct AddressChangeRow {
    pub(super) id: ArticleAddressChangeId,
    pub(super) previous_language: String,
    pub(super) previous_address_id: Uuid,
    pub(super) previous_slug: Option<String>,
    pub(super) language: String,
    pub(super) address_id: Uuid,
    pub(super) slug: Option<String>,
    pub(super) reason: Option<String>,
    pub(super) reason_redacted: bool,
    pub(super) actor_id: Option<IdentityId>,
    pub(super) actor_username: Option<String>,
    pub(super) actor_kind: Option<String>,
    pub(super) created_at: String,
}

pub(super) struct NewAddressChange<'a> {
    pub(super) id: ArticleAddressChangeId,
    pub(super) article: &'a ArticleAddressRow,
    pub(super) language: ContentLanguage,
    pub(super) slug: &'a str,
    pub(super) claims_address: bool,
    pub(super) reason: Option<&'a AddressChangeReason>,
    pub(super) actor: IdentityId,
}

pub(super) async fn lock_article_address(
    connection: &mut PgConnection,
    article: &ArticleLookup,
) -> Result<Option<ArticleAddressRow>, sqlx::Error> {
    let keys = LookupKeys::from(article);
    sqlx::query_as(
        "SELECT id, language, slug, translation_group_id
         FROM articles
         WHERE id = COALESCE(
             $1,
             (SELECT article_id FROM article_addresses
                 WHERE language = $2 AND slug = $3 AND redacted_at IS NULL)
         )
         FOR NO KEY UPDATE",
    )
    .bind(keys.id)
    .bind(keys.language)
    .bind(keys.slug)
    .fetch_optional(connection)
    .await
}

pub(super) async fn find_address_owner(
    connection: &mut PgConnection,
    language: ContentLanguage,
    slug: &str,
) -> Result<Option<AddressOwner>, sqlx::Error> {
    sqlx::query_as(
        "SELECT article_id, redacted_at IS NOT NULL AS redacted
         FROM article_addresses
         WHERE language = $1 AND slug = $2",
    )
    .bind(language.as_str())
    .bind(slug)
    .fetch_optional(connection)
    .await
}

pub(in crate::articles) async fn claim_address(
    connection: &mut PgConnection,
    article: ArticleId,
    language: ContentLanguage,
    slug: &str,
) -> Result<bool, sqlx::Error> {
    let claimed = sqlx::query(
        "INSERT INTO article_addresses (language, slug, article_id)
         VALUES ($1, $2, $3)
         ON CONFLICT (language, slug) DO NOTHING",
    )
    .bind(language.as_str())
    .bind(slug)
    .bind(article)
    .execute(connection)
    .await?;
    Ok(claimed.rows_affected() == 1)
}

pub(super) async fn update_article_address(
    connection: &mut PgConnection,
    article: ArticleId,
    language: ContentLanguage,
    slug: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE articles SET language = $2, slug = $3 WHERE id = $1")
        .bind(article)
        .bind(language.as_str())
        .bind(slug)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn insert_address_change(
    connection: &mut PgConnection,
    change: &NewAddressChange<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO article_address_changes
             (id, article_id, previous_language, previous_slug, language, slug, claims_address,
              reason, actor_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(change.id)
    .bind(change.article.id)
    .bind(&change.article.language)
    .bind(&change.article.slug)
    .bind(change.language.as_str())
    .bind(change.slug)
    .bind(change.claims_address)
    .bind(change.reason.map(AddressChangeReason::as_str))
    .bind(change.actor)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn find_changes_of_account(
    connection: &mut PgConnection,
    account: IdentityId,
    window: Duration,
) -> Result<AddressUsage, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) AS count,
                $2 - extract(epoch FROM now() - min(created_at))::float8 AS reset_seconds
         FROM article_address_changes
         WHERE actor_id = $1 AND created_at > now() - make_interval(secs => $2)",
    )
    .bind(account)
    .bind(window.as_secs_f64())
    .fetch_one(connection)
    .await
}

pub(super) async fn find_claims_of_article(
    connection: &mut PgConnection,
    article: ArticleId,
    window: Duration,
) -> Result<AddressUsage, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) AS count,
                $2 - extract(epoch FROM now() - min(created_at))::float8 AS reset_seconds
         FROM article_address_changes
         WHERE article_id = $1
             AND claims_address
             AND created_at > now() - make_interval(secs => $2)",
    )
    .bind(article)
    .bind(window.as_secs_f64())
    .fetch_one(connection)
    .await
}

pub(super) async fn list_address_changes(
    connection: &mut PgConnection,
    article: ArticleId,
    before: Option<ArticleAddressChangeId>,
    limit: i64,
) -> Result<Vec<AddressChangeRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT article_address_changes.id,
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
                article_address_changes.actor_id,
                identities.username AS actor_username,
                identities.kind AS actor_kind,
                to_char(article_address_changes.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM article_address_changes
         LEFT JOIN identities ON identities.id = article_address_changes.actor_id
         JOIN article_addresses AS previous_address
             ON previous_address.article_id = article_address_changes.article_id
            AND previous_address.language = article_address_changes.previous_language
            AND previous_address.slug = article_address_changes.previous_slug
         JOIN article_addresses AS address
             ON address.article_id = article_address_changes.article_id
            AND address.language = article_address_changes.language
            AND address.slug = article_address_changes.slug
         WHERE article_address_changes.article_id = $1 AND article_address_changes.id < $2
         ORDER BY article_address_changes.id DESC
         LIMIT $3",
    )
    .bind(article)
    .bind(before.map_or(Uuid::max(), |change| change.as_uuid()))
    .bind(limit)
    .fetch_all(connection)
    .await
}

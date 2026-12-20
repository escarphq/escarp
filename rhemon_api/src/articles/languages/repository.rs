// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::PgConnection;
use uuid::Uuid;

use super::ArticleLanguageChangeId;
use crate::{
    accounts::IdentityId,
    articles::{ArticleId, ArticleLookup, repository::lookup_keys},
    content_language::ContentLanguage,
};

#[derive(sqlx::FromRow)]
pub(super) struct ArticleLanguageRow {
    pub(super) id: ArticleId,
    pub(super) language: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct LanguageChangeRow {
    pub(super) id: ArticleLanguageChangeId,
    pub(super) previous_language: String,
    pub(super) language: String,
    pub(super) actor_id: IdentityId,
    pub(super) actor_username: String,
    pub(super) created_at: String,
}

pub(super) struct NewLanguageChange<'a> {
    pub(super) id: ArticleLanguageChangeId,
    pub(super) article: &'a ArticleLanguageRow,
    pub(super) language: ContentLanguage,
    pub(super) actor: IdentityId,
}

pub(super) async fn lock_article_language(
    connection: &mut PgConnection,
    article: &ArticleLookup,
) -> Result<Option<ArticleLanguageRow>, sqlx::Error> {
    let (id, slug) = lookup_keys(article);
    sqlx::query_as("SELECT id, language FROM articles WHERE id = $1 OR slug = $2 FOR NO KEY UPDATE")
        .bind(id)
        .bind(slug)
        .fetch_optional(connection)
        .await
}

pub(super) async fn update_article_language(
    connection: &mut PgConnection,
    article: ArticleId,
    language: ContentLanguage,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE articles SET language = $2 WHERE id = $1")
        .bind(article)
        .bind(language.as_str())
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn insert_language_change(
    connection: &mut PgConnection,
    change: &NewLanguageChange<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO article_language_changes
             (id, article_id, previous_language, language, actor_id)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(change.id)
    .bind(change.article.id)
    .bind(&change.article.language)
    .bind(change.language.as_str())
    .bind(change.actor)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn list_language_changes(
    connection: &mut PgConnection,
    article: ArticleId,
    before: Option<ArticleLanguageChangeId>,
    limit: i64,
) -> Result<Vec<LanguageChangeRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT article_language_changes.id,
                article_language_changes.previous_language,
                article_language_changes.language,
                article_language_changes.actor_id,
                identities.username AS actor_username,
                to_char(article_language_changes.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM article_language_changes
         JOIN identities ON identities.id = article_language_changes.actor_id
         WHERE article_language_changes.article_id = $1 AND article_language_changes.id < $2
         ORDER BY article_language_changes.id DESC
         LIMIT $3",
    )
    .bind(article)
    .bind(before.map_or(Uuid::max(), |change| change.as_uuid()))
    .bind(limit)
    .fetch_all(connection)
    .await
}

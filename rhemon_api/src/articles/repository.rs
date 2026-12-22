// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use rhemon_core::document::{CURRENT_SCHEMA_VERSION, Document};
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use super::{
    ArticleCursor, ArticleId, ArticleLookup, ArticleReference, ArticleSlug, ArticleSummary,
    ArticleTitle, PublishingLimits, RandomArticle, RestoredFrom, RevisionAuthor, RevisionId,
    RevisionMetadata, RevisionSummary, TextKind,
};
use crate::{
    accounts::{IdentityId, IdentityKind},
    content_language::{ContentLanguage, ContentLanguageFilter},
    licences::{CURRENT_LICENCE_KEY, CURRENT_TERMS_VERSION, LicenceReference},
    media::MediaId,
};

const AUTHOR_PUBLICATIONS_LOCK_NAMESPACE: i32 = 0x6172_7469;

pub(super) struct NewRevision<'a> {
    pub(super) id: RevisionId,
    pub(super) article_id: ArticleId,
    pub(super) parent_id: Option<RevisionId>,
    pub(super) author: IdentityId,
    pub(super) summary: &'a RevisionSummary,
    pub(super) document: &'a str,
    pub(super) translation_source: Option<RevisionId>,
    pub(super) restored_from: Option<RevisionId>,
    pub(super) reverted: Option<RevisionId>,
}

#[derive(sqlx::FromRow)]
pub(super) struct PublishingUsage {
    pub(super) creations: i64,
    pub(super) revisions: i64,
    pub(super) stored_bytes: i64,
    pub(super) creations_reset_seconds: Option<f64>,
    pub(super) revisions_reset_seconds: Option<f64>,
    pub(super) stored_bytes_reset_seconds: Option<f64>,
}

#[derive(sqlx::FromRow)]
pub(super) struct RestoreUsage {
    pub(super) count: i64,
    pub(super) reset_seconds: Option<f64>,
}

#[derive(sqlx::FromRow)]
pub(super) struct RevisionRow {
    id: RevisionId,
    parent_revision_id: Option<RevisionId>,
    author_identity_id: IdentityId,
    author_username: String,
    #[sqlx(try_from = "String")]
    author_kind: IdentityKind,
    summary: String,
    created_at: String,
    restored_from_revision_id: Option<RevisionId>,
    restored_from_created_at: Option<String>,
    reverted_revision_id: Option<RevisionId>,
    licence_key: Option<String>,
    licence_terms_version: Option<String>,
    redacted_at: Option<String>,
    summary_redacted: bool,
}

impl From<RevisionRow> for RevisionMetadata {
    fn from(row: RevisionRow) -> Self {
        Self {
            id: row.id,
            parent_id: row.parent_revision_id,
            author: RevisionAuthor {
                id: row.author_identity_id,
                username: row.author_username,
                kind: row.author_kind,
            },
            summary: row.summary,
            created_at: row.created_at,
            restored_from: row
                .restored_from_revision_id
                .zip(row.restored_from_created_at)
                .map(|(revision_id, created_at)| RestoredFrom {
                    revision_id,
                    created_at,
                }),
            reverted_revision_id: row.reverted_revision_id,
            licence: LicenceReference::from_stored(row.licence_key, row.licence_terms_version),
            redacted_at: row.redacted_at,
            summary_redacted: row.summary_redacted,
        }
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct ArticleHeadRow {
    pub(super) id: ArticleId,
    pub(super) head_revision_id: RevisionId,
    pub(super) slug: String,
    pub(super) language: String,
    pub(super) text_kind: String,
    pub(super) title: String,
    pub(super) title_redacted: bool,
}

impl From<ArticleHeadRow> for ArticleReference {
    fn from(row: ArticleHeadRow) -> Self {
        Self {
            id: row.id,
            language: ContentLanguage::from_stored(&row.language),
            slug: row.slug,
            title: row.title,
            title_redacted: row.title_redacted,
            text_kind: TextKind::from_stored(&row.text_kind),
        }
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct ArticleSummaryRow {
    pub(super) article_id: ArticleId,
    slug: String,
    language: String,
    text_kind: String,
    title: String,
    title_redacted: bool,
    article_created_at: String,
    article_updated_at: String,
    pub(super) updated_at_micros: i64,
    #[sqlx(flatten)]
    revision: RevisionRow,
}

impl From<ArticleSummaryRow> for ArticleSummary {
    fn from(row: ArticleSummaryRow) -> Self {
        Self {
            article_id: row.article_id,
            slug: row.slug,
            language: ContentLanguage::from_stored(&row.language),
            text_kind: TextKind::from_stored(&row.text_kind),
            title: row.title,
            title_redacted: row.title_redacted,
            created_at: row.article_created_at,
            updated_at: row.article_updated_at,
            revision: RevisionMetadata::from(row.revision),
        }
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct ArticleRevisionRow {
    pub(super) article_id: ArticleId,
    pub(super) slug: String,
    pub(super) language: String,
    pub(super) text_kind: String,
    pub(super) title_redacted: bool,
    #[sqlx(flatten)]
    pub(super) revision: RevisionRow,
    pub(super) document_bytes: i32,
}

#[derive(sqlx::FromRow)]
pub(super) struct TranslationSourceRow {
    pub(super) article_id: ArticleId,
    pub(super) revision_id: RevisionId,
    pub(super) language: String,
    pub(super) slug: String,
    pub(super) current_title: String,
    pub(super) created_at: String,
    pub(super) document_bytes: i32,
}

pub(super) async fn insert_article(
    connection: &mut PgConnection,
    id: ArticleId,
    slug: &ArticleSlug,
    language: ContentLanguage,
    text_kind: TextKind,
    title: &ArticleTitle,
    head: RevisionId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO articles (id, slug, language, text_kind, title, head_revision_id)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(slug.as_str())
    .bind(language.as_str())
    .bind(text_kind.as_str())
    .bind(title.as_str())
    .bind(head)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) fn encode_document(document: &Document) -> Result<String, sqlx::Error> {
    serde_json::to_string(document).map_err(|error| sqlx::Error::Encode(Box::new(error)))
}

pub(super) async fn insert_revision(
    connection: &mut PgConnection,
    revision: &NewRevision<'_>,
) -> Result<(), sqlx::Error> {
    let schema_version = i32::try_from(CURRENT_SCHEMA_VERSION)
        .map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    sqlx::query(
        "INSERT INTO article_revisions
             (id, article_id, parent_revision_id, author_identity_id, summary, schema_version,
              document, translation_source_revision_id, restored_from_revision_id,
              reverted_revision_id, licence_key, licence_terms_version, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7::jsonb, $8, $9, $10, $11, $12,
                 CASE WHEN $3::uuid IS NULL THEN now() ELSE clock_timestamp() END)",
    )
    .bind(revision.id)
    .bind(revision.article_id)
    .bind(revision.parent_id)
    .bind(revision.author)
    .bind(revision.summary.as_str())
    .bind(schema_version)
    .bind(revision.document)
    .bind(revision.translation_source)
    .bind(revision.restored_from)
    .bind(revision.reverted)
    .bind(CURRENT_LICENCE_KEY)
    .bind(CURRENT_TERMS_VERSION)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn lock_author_publications(
    connection: &mut PgConnection,
    author: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
        .bind(AUTHOR_PUBLICATIONS_LOCK_NAMESPACE)
        .bind(author_lock_key(author))
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) fn author_lock_key(author: IdentityId) -> i32 {
    let (high, low) = author.as_uuid().as_u64_pair();
    let folded = high ^ low;
    (folded ^ (folded >> 32)) as i32
}

pub(super) async fn find_publishing_usage(
    connection: &mut PgConnection,
    authors: &[IdentityId],
    limits: &PublishingLimits,
) -> Result<PublishingUsage, sqlx::Error> {
    sqlx::query_as(
        "SELECT
             count(*) FILTER (WHERE age < $2 AND parent_revision_id IS NULL) AS creations,
             count(*) FILTER (WHERE age < $2) AS revisions,
             COALESCE(sum(stored_bytes) FILTER (WHERE age < $3), 0)::int8 AS stored_bytes,
             $2 - max(age) FILTER (WHERE age < $2 AND parent_revision_id IS NULL)
                 AS creations_reset_seconds,
             $2 - max(age) FILTER (WHERE age < $2) AS revisions_reset_seconds,
             $3 - max(age) FILTER (WHERE age < $3) AS stored_bytes_reset_seconds
         FROM (
             SELECT parent_revision_id,
                    pg_column_size(document) AS stored_bytes,
                    extract(epoch FROM now() - created_at)::float8 AS age
             FROM article_revisions
             WHERE author_identity_id = ANY($1)
               AND created_at > now() - make_interval(secs => GREATEST($2, $3))
         ) AS recent",
    )
    .bind(authors)
    .bind(limits.window.as_secs_f64())
    .bind(limits.stored_bytes_window.as_secs_f64())
    .fetch_one(connection)
    .await
}

pub(super) async fn find_seconds_since_edit_by(
    connection: &mut PgConnection,
    article: ArticleId,
    authors: &[IdentityId],
) -> Result<Option<f64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT extract(epoch FROM now() - max(created_at))::float8
         FROM article_revisions
         WHERE article_id = $1 AND author_identity_id = ANY($2)",
    )
    .bind(article)
    .bind(authors)
    .fetch_one(connection)
    .await
}

pub(super) async fn find_restore_usage(
    connection: &mut PgConnection,
    author: IdentityId,
    window: Duration,
) -> Result<RestoreUsage, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) AS count,
                $2 - extract(epoch FROM now() - min(created_at))::float8 AS reset_seconds
         FROM article_revisions
         WHERE author_identity_id = $1
             AND restored_from_revision_id IS NOT NULL
             AND created_at > now() - make_interval(secs => $2)",
    )
    .bind(author)
    .bind(window.as_secs_f64())
    .fetch_one(connection)
    .await
}

pub(super) async fn find_restorable_document(
    connection: &mut PgConnection,
    lookup: &ArticleLookup,
    revision: RevisionId,
) -> Result<Option<Value>, sqlx::Error> {
    let keys = LookupKeys::from(lookup);
    sqlx::query_scalar(
        "SELECT article_revisions.document
         FROM articles
         JOIN article_revisions
             ON article_revisions.article_id = articles.id
            AND article_revisions.id = $4
         WHERE articles.id = COALESCE(
             $1,
             (SELECT article_id FROM article_addresses
                 WHERE language = $2 AND slug = $3 AND redacted_at IS NULL)
         )",
    )
    .bind(keys.id)
    .bind(keys.language)
    .bind(keys.slug)
    .bind(revision)
    .fetch_optional(connection)
    .await
}

pub(super) async fn find_removed_document_media(
    connection: &mut PgConnection,
    revision: RevisionId,
) -> Result<Vec<MediaId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT media.id
         FROM article_revision_media
         JOIN media ON media.id = article_revision_media.media_id
         JOIN article_revisions ON article_revisions.id = article_revision_media.revision_id
         WHERE article_revision_media.revision_id = $1
             AND media.status = 'removed'
             AND EXISTS (
                 SELECT 1
                 FROM jsonb_each(article_revisions.document -> 'nodes') AS node
                 WHERE media.id::text IN (
                     node.value ->> 'media',
                     node.value #>> '{style,background,image,media}'
                 )
             )
         ORDER BY media.id",
    )
    .bind(revision)
    .fetch_all(connection)
    .await
}

pub(super) async fn find_restore_head(
    connection: &mut PgConnection,
    lookup: &ArticleLookup,
    revision: RevisionId,
) -> Result<Option<(ArticleId, RevisionId)>, sqlx::Error> {
    let keys = LookupKeys::from(lookup);
    sqlx::query_as(
        "SELECT articles.id, articles.head_revision_id
         FROM articles
         JOIN article_revisions
             ON article_revisions.article_id = articles.id
            AND article_revisions.id = $4
         WHERE articles.id = COALESCE(
             $1,
             (SELECT article_id FROM article_addresses
                 WHERE language = $2 AND slug = $3 AND redacted_at IS NULL)
         )",
    )
    .bind(keys.id)
    .bind(keys.language)
    .bind(keys.slug)
    .bind(revision)
    .fetch_optional(connection)
    .await
}

pub(super) async fn lock_article_head(
    connection: &mut PgConnection,
    lookup: &ArticleLookup,
) -> Result<Option<(ArticleId, RevisionId)>, sqlx::Error> {
    let keys = LookupKeys::from(lookup);
    sqlx::query_as(
        "SELECT id, head_revision_id
         FROM articles
         WHERE id = COALESCE(
             $1,
             (SELECT article_id FROM article_addresses
                 WHERE language = $2 AND slug = $3 AND redacted_at IS NULL)
         )
         FOR UPDATE",
    )
    .bind(keys.id)
    .bind(keys.language)
    .bind(keys.slug)
    .fetch_optional(connection)
    .await
}

pub(super) async fn load_revision_document(
    executor: impl PgExecutor<'_>,
    revision: RevisionId,
) -> Result<Value, sqlx::Error> {
    sqlx::query_scalar("SELECT document FROM article_revisions WHERE id = $1")
        .bind(revision)
        .fetch_one(executor)
        .await
}

pub(super) async fn update_article_head(
    connection: &mut PgConnection,
    article: ArticleId,
    head: RevisionId,
    title: &ArticleTitle,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE articles
         SET head_revision_id = $2,
             title = $3,
             title_redacted = false,
             updated_at = (SELECT created_at FROM article_revisions WHERE id = $2)
         WHERE id = $1",
    )
    .bind(article)
    .bind(head)
    .bind(title.as_str())
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) struct LookupKeys<'a> {
    pub(super) id: Option<ArticleId>,
    pub(super) language: Option<&'static str>,
    pub(super) slug: Option<&'a str>,
}

impl<'a> From<&'a ArticleLookup> for LookupKeys<'a> {
    fn from(lookup: &'a ArticleLookup) -> Self {
        match lookup {
            ArticleLookup::Id(id) => Self {
                id: Some(*id),
                language: None,
                slug: None,
            },
            ArticleLookup::Address { language, slug } => Self {
                id: None,
                language: Some(language.as_str()),
                slug: Some(slug.as_str()),
            },
        }
    }
}

pub(super) async fn find_article_head(
    connection: &mut PgConnection,
    lookup: &ArticleLookup,
) -> Result<Option<ArticleHeadRow>, sqlx::Error> {
    let keys = LookupKeys::from(lookup);
    sqlx::query_as(
        "SELECT id, head_revision_id, slug, language, text_kind, title, title_redacted
         FROM articles
         WHERE id = COALESCE(
             $1,
             (SELECT article_id FROM article_addresses
                 WHERE language = $2 AND slug = $3 AND redacted_at IS NULL)
         )",
    )
    .bind(keys.id)
    .bind(keys.language)
    .bind(keys.slug)
    .fetch_optional(connection)
    .await
}

macro_rules! article_list_query {
    ($articles:literal) => {
        concat!(
            "SELECT articles.id AS article_id,
                    articles.slug,
                    articles.language,
                    articles.text_kind,
                    articles.title,
                    articles.title_redacted,
                    to_char(articles.created_at AT TIME ZONE 'UTC',
                            'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS article_created_at,
                    to_char(articles.updated_at AT TIME ZONE 'UTC',
                            'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS article_updated_at,
                    (extract(epoch FROM articles.updated_at) * 1000000)::int8
                        AS updated_at_micros,
                    article_revisions.id,
                    article_revisions.parent_revision_id,
                    article_revisions.author_identity_id,
                    identities.username AS author_username,
                    identities.kind AS author_kind,
                    article_revisions.summary,
                    to_char(article_revisions.created_at AT TIME ZONE 'UTC',
                            'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                    article_revisions.restored_from_revision_id,
                    to_char(restored.created_at AT TIME ZONE 'UTC',
                            'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS restored_from_created_at,
                    article_revisions.reverted_revision_id,
                    article_revisions.licence_key,
                    article_revisions.licence_terms_version,
                    to_char(article_revisions.redacted_at AT TIME ZONE 'UTC',
                            'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS redacted_at,
                    article_revisions.summary_redacted
             FROM ",
            $articles,
            " JOIN article_revisions
                 ON article_revisions.article_id = articles.id
                AND article_revisions.id = articles.head_revision_id
             JOIN identities ON identities.id = article_revisions.author_identity_id
             LEFT JOIN article_revisions AS restored
                 ON restored.article_id = article_revisions.article_id
                AND restored.id = article_revisions.restored_from_revision_id
             WHERE (articles.updated_at, articles.id) < (
                 COALESCE('epoch'::timestamptz + $1 * interval '1 microsecond', 'infinity'),
                 $2
             )
             ORDER BY articles.updated_at DESC, articles.id DESC
             LIMIT $3"
        )
    };
}

const ARTICLE_LIST: &str = article_list_query!("articles");

const ARTICLE_LIST_BY_LANGUAGE: &str = article_list_query!(
    "unnest($4::text[]) AS filter (language)
     CROSS JOIN LATERAL (
         SELECT *
         FROM articles
         WHERE articles.language = filter.language
             AND (articles.updated_at, articles.id) < (
                 COALESCE('epoch'::timestamptz + $1 * interval '1 microsecond', 'infinity'),
                 $2
             )
         ORDER BY articles.updated_at DESC, articles.id DESC
         LIMIT $3
     ) AS articles"
);

pub(super) async fn list_articles(
    pool: &PgPool,
    language: Option<&ContentLanguageFilter>,
    after: Option<ArticleCursor>,
    limit: i64,
) -> Result<Vec<ArticleSummaryRow>, sqlx::Error> {
    let query = sqlx::query_as(if language.is_some() {
        ARTICLE_LIST_BY_LANGUAGE
    } else {
        ARTICLE_LIST
    })
    .bind(after.map(|cursor| cursor.updated_at_micros))
    .bind(after.map_or(Uuid::max(), |cursor| cursor.article_id.as_uuid()))
    .bind(limit);
    match language {
        Some(language) => query.bind(language.languages()),
        None => query,
    }
    .fetch_all(pool)
    .await
}

const RANDOM_ARTICLE: &str = "SELECT article_id, slug, language
     FROM (
         (SELECT id AS article_id, slug, language, 0 AS pass
          FROM articles
          WHERE random_key >= (SELECT random())
          ORDER BY random_key
          LIMIT 1)
         UNION ALL
         (SELECT id AS article_id, slug, language, 1 AS pass
          FROM articles
          ORDER BY random_key
          LIMIT 1)
     ) AS candidates
     ORDER BY pass
     LIMIT 1";

const RANDOM_ARTICLE_BY_LANGUAGE: &str =
    "WITH point AS MATERIALIZED (SELECT random() AS random_key)
     SELECT candidates.article_id, candidates.slug, candidates.language
     FROM point
     CROSS JOIN unnest($1::text[]) AS filter (language)
     CROSS JOIN LATERAL (
         (SELECT id AS article_id, slug, language, random_key, 0 AS pass
          FROM articles
          WHERE articles.language = filter.language
              AND articles.random_key >= point.random_key
          ORDER BY random_key
          LIMIT 1)
         UNION ALL
         (SELECT id AS article_id, slug, language, random_key, 1 AS pass
          FROM articles
          WHERE articles.language = filter.language
          ORDER BY random_key
          LIMIT 1)
     ) AS candidates
     ORDER BY candidates.pass, candidates.random_key
     LIMIT 1";

pub(super) async fn find_random_article(
    pool: &PgPool,
    language: Option<&ContentLanguageFilter>,
) -> Result<Option<RandomArticle>, sqlx::Error> {
    let query = match language {
        Some(language) => sqlx::query_as(RANDOM_ARTICLE_BY_LANGUAGE).bind(language.languages()),
        None => sqlx::query_as(RANDOM_ARTICLE),
    };
    let article: Option<(ArticleId, String, String)> = query.fetch_optional(pool).await?;
    Ok(article.map(|(article_id, slug, language)| RandomArticle {
        article_id,
        slug,
        language: ContentLanguage::from_stored(&language),
    }))
}

pub(super) async fn find_article_revision(
    executor: impl PgExecutor<'_>,
    lookup: &ArticleLookup,
    revision: Option<RevisionId>,
) -> Result<Option<ArticleRevisionRow>, sqlx::Error> {
    let keys = LookupKeys::from(lookup);
    sqlx::query_as(
        "SELECT articles.id AS article_id,
                articles.slug,
                articles.language,
                articles.text_kind,
                articles.title_redacted,
                article_revisions.id,
                article_revisions.parent_revision_id,
                article_revisions.author_identity_id,
                identities.username AS author_username,
                identities.kind AS author_kind,
                article_revisions.summary,
                to_char(article_revisions.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                article_revisions.restored_from_revision_id,
                to_char(restored.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS restored_from_created_at,
                    article_revisions.reverted_revision_id,
                article_revisions.licence_key,
                article_revisions.licence_terms_version,
                    to_char(article_revisions.redacted_at AT TIME ZONE 'UTC',
                            'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS redacted_at,
                    article_revisions.summary_redacted,
                article_revisions.document_bytes
         FROM articles
         JOIN article_revisions
             ON article_revisions.article_id = articles.id
            AND article_revisions.id = COALESCE($4, articles.head_revision_id)
         JOIN identities ON identities.id = article_revisions.author_identity_id
         LEFT JOIN article_revisions AS restored
             ON restored.article_id = article_revisions.article_id
            AND restored.id = article_revisions.restored_from_revision_id
         WHERE articles.id = COALESCE(
             $1,
             (SELECT article_id FROM article_addresses
                 WHERE language = $2 AND slug = $3 AND redacted_at IS NULL)
         )",
    )
    .bind(keys.id)
    .bind(keys.language)
    .bind(keys.slug)
    .bind(revision)
    .fetch_optional(executor)
    .await
}

pub(super) async fn find_translation_source(
    pool: &PgPool,
    article: ArticleId,
) -> Result<Option<TranslationSourceRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT source_articles.id AS article_id,
                sources.id AS revision_id,
                source_articles.language,
                source_articles.slug,
                source_articles.title AS current_title,
                to_char(sources.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                sources.document_bytes
         FROM article_revisions AS roots
         JOIN article_revisions AS sources
             ON sources.id = roots.translation_source_revision_id
         JOIN articles AS source_articles ON source_articles.id = sources.article_id
         WHERE roots.article_id = $1 AND roots.parent_revision_id IS NULL",
    )
    .bind(article)
    .fetch_optional(pool)
    .await
}

pub(super) async fn list_revisions(
    connection: &mut PgConnection,
    article: ArticleId,
    before: Option<RevisionId>,
    limit: i64,
) -> Result<Vec<RevisionRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT article_revisions.id,
                article_revisions.parent_revision_id,
                article_revisions.author_identity_id,
                identities.username AS author_username,
                identities.kind AS author_kind,
                article_revisions.summary,
                to_char(article_revisions.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                article_revisions.restored_from_revision_id,
                to_char(restored.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS restored_from_created_at,
                    article_revisions.reverted_revision_id,
                article_revisions.licence_key,
                article_revisions.licence_terms_version,
                    to_char(article_revisions.redacted_at AT TIME ZONE 'UTC',
                            'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS redacted_at,
                    article_revisions.summary_redacted
         FROM article_revisions
         JOIN identities ON identities.id = article_revisions.author_identity_id
         LEFT JOIN article_revisions AS restored
             ON restored.article_id = article_revisions.article_id
            AND restored.id = article_revisions.restored_from_revision_id
         WHERE article_revisions.article_id = $1 AND article_revisions.id < $2
         ORDER BY article_revisions.id DESC
         LIMIT $3",
    )
    .bind(article)
    .bind(before.map_or(Uuid::max(), |revision| revision.as_uuid()))
    .bind(limit)
    .fetch_all(connection)
    .await
}

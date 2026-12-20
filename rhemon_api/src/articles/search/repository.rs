// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use futures_util::TryStreamExt;
use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use crate::articles::{ArticleId, RevisionId};

#[derive(sqlx::FromRow)]
pub(super) struct CurrentArticleRow {
    pub(super) article_id: ArticleId,
    pub(super) slug: String,
    pub(super) language: String,
    pub(super) title: String,
    pub(super) updated_at: String,
    pub(super) search_version: i64,
}

#[derive(sqlx::FromRow)]
pub(super) struct PublishedArticleRow {
    pub(super) article_id: ArticleId,
    pub(super) revision_id: RevisionId,
    pub(super) search_version: i64,
    pub(super) language: String,
    pub(super) document: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct SearchIndexRow {
    pub(super) name: String,
    pub(super) structure: String,
    pub(super) is_building: bool,
    pub(super) last_article_id: Option<ArticleId>,
    pub(super) indexed_version: i64,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ArticleVersion {
    pub(super) article_id: ArticleId,
    pub(super) search_version: i64,
}

pub(super) async fn find_current_articles(
    db: &PgPool,
    articles: &[Uuid],
) -> Result<Vec<CurrentArticleRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id AS article_id,
                slug,
                language,
                title,
                to_char(updated_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at,
                search_version
         FROM articles
         WHERE id = ANY($1)",
    )
    .bind(articles)
    .fetch_all(db)
    .await
}

pub(super) async fn load_published_articles(
    db: &PgPool,
    selection: Option<&[Uuid]>,
    after: Option<ArticleId>,
    limit: i64,
    max_document_bytes: usize,
) -> Result<Vec<PublishedArticleRow>, sqlx::Error> {
    let mut rows = sqlx::query_as::<_, PublishedArticleRow>(
        "SELECT articles.id AS article_id,
                revisions.id AS revision_id,
                articles.search_version,
                articles.language,
                revisions.document::text AS document
         FROM articles
         JOIN article_revisions AS revisions ON revisions.id = articles.head_revision_id
         WHERE ($1::uuid[] IS NULL OR articles.id = ANY($1))
             AND ($2::uuid IS NULL OR articles.id > $2)
         ORDER BY articles.id
         LIMIT $3",
    )
    .bind(selection)
    .bind(after)
    .bind(limit)
    .fetch(db);
    let mut articles = Vec::new();
    let mut document_bytes = 0;
    while let Some(article) = rows.try_next().await? {
        document_bytes += article.document.len();
        articles.push(article);
        if document_bytes >= max_document_bytes {
            break;
        }
    }
    Ok(articles)
}

pub(super) async fn claim_changed_articles(
    db: &PgPool,
    limit: i64,
    lease: Duration,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "WITH claimed AS (
             SELECT article_id
             FROM article_search_outbox
             WHERE available_at <= now()
                 AND EXISTS (SELECT FROM article_search_indexes WHERE state <> 'retired')
             ORDER BY available_at
             LIMIT $1
             FOR UPDATE SKIP LOCKED
         )
         UPDATE article_search_outbox AS outbox
         SET attempts = attempts + 1,
             available_at = now() + make_interval(secs => $2)
         FROM claimed
         WHERE outbox.article_id = claimed.article_id
         RETURNING outbox.article_id",
    )
    .bind(limit)
    .bind(lease.as_secs_f64())
    .fetch_all(db)
    .await
}

pub(super) async fn release_changed_articles(
    db: &PgPool,
    articles: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_search_outbox
         SET attempts = greatest(attempts - 1, 0), available_at = now()
         WHERE article_id = ANY($1)",
    )
    .bind(articles)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn complete_changed_articles(
    db: &PgPool,
    indexes: &[String],
    articles: &[ArticleVersion],
) -> Result<bool, sqlx::Error> {
    let Some(highest) = articles.iter().map(|article| article.search_version).max() else {
        return Ok(true);
    };
    let (ids, versions) = split_versions(articles);
    let mut transaction = db.begin().await?;
    sqlx::query("LOCK TABLE article_search_indexes IN ROW EXCLUSIVE MODE")
        .execute(&mut *transaction)
        .await?;
    let newest = find_newest_index(&mut *transaction).await?;
    if !newest.is_some_and(|newest| indexes.contains(&newest.name)) {
        return Ok(false);
    }
    sqlx::query(
        "DELETE FROM article_search_outbox
         WHERE article_id IN (
             SELECT outbox.article_id
             FROM article_search_outbox AS outbox
             JOIN unnest($1::uuid[], $2::bigint[]) AS indexed (article_id, search_version)
                 ON indexed.article_id = outbox.article_id
                 AND indexed.search_version >= outbox.search_version
             FOR UPDATE OF outbox SKIP LOCKED
         )",
    )
    .bind(&ids)
    .bind(&versions)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "WITH written AS (
             SELECT name
             FROM article_search_indexes
             WHERE name = ANY($1) AND indexed_version < $2
             ORDER BY name
             FOR UPDATE
         )
         UPDATE article_search_indexes AS indexes
         SET indexed_version = $2
         FROM written
         WHERE indexes.name = written.name",
    )
    .bind(indexes)
    .bind(highest)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(true)
}

pub(super) async fn postpone_articles(
    db: &PgPool,
    articles: &[ArticleVersion],
    first_delay: Duration,
    longest_delay: Duration,
) -> Result<(), sqlx::Error> {
    if articles.is_empty() {
        return Ok(());
    }
    let (ids, versions) = split_versions(articles);
    sqlx::query(
        "INSERT INTO article_search_outbox AS outbox
             (article_id, search_version, attempts, available_at)
         SELECT article_id, search_version, 1, now() + make_interval(secs => $3)
         FROM unnest($1::uuid[], $2::bigint[]) AS postponed (article_id, search_version)
         ORDER BY article_id
         ON CONFLICT (article_id) DO UPDATE
         SET available_at = now() + make_interval(
                 secs => least($3 * power(2, least(greatest(outbox.attempts - 1, 0), 20)), $4)
             )
         WHERE outbox.search_version = excluded.search_version",
    )
    .bind(&ids)
    .bind(&versions)
    .bind(first_delay.as_secs_f64())
    .bind(longest_delay.as_secs_f64())
    .execute(db)
    .await?;
    Ok(())
}

fn split_versions(articles: &[ArticleVersion]) -> (Vec<Uuid>, Vec<i64>) {
    articles
        .iter()
        .map(|article| (article.article_id.as_uuid(), article.search_version))
        .unzip()
}

pub(super) async fn find_newest_index(
    db: impl PgExecutor<'_>,
) -> Result<Option<SearchIndexRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT name, structure, state = 'building' AS is_building, last_article_id,
                indexed_version
         FROM article_search_indexes
         WHERE state <> 'retired'
         ORDER BY created_at DESC, name DESC
         LIMIT 1",
    )
    .fetch_optional(db)
    .await
}

pub(super) async fn list_writable_indexes(
    db: &PgPool,
    structure: &str,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT name
         FROM article_search_indexes
         WHERE state <> 'retired'
             AND structure = $1
             AND $1 = (
                 SELECT structure
                 FROM article_search_indexes
                 WHERE state <> 'retired'
                 ORDER BY created_at DESC, name DESC
                 LIMIT 1
             )
         ORDER BY name",
    )
    .bind(structure)
    .fetch_all(db)
    .await
}

pub(super) async fn adopt_index_structure(
    db: &PgPool,
    name: &str,
    structure: &str,
) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;
    lock_indexes(&mut transaction).await?;
    let newest: Option<String> = sqlx::query_scalar(
        "SELECT structure
         FROM article_search_indexes
         WHERE state <> 'retired'
         ORDER BY created_at DESC, name DESC
         LIMIT 1",
    )
    .fetch_optional(&mut *transaction)
    .await?;
    if newest.as_deref() != Some(structure) {
        insert_new_index(&mut transaction, name, structure).await?;
    }
    transaction.commit().await
}

pub(super) async fn start_index(
    db: &PgPool,
    name: &str,
    structure: &str,
) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;
    lock_indexes(&mut transaction).await?;
    insert_new_index(&mut transaction, name, structure).await?;
    transaction.commit().await
}

pub(super) async fn restart_index_build(
    db: &PgPool,
    lost: &SearchIndexRow,
    name: &str,
) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;
    lock_indexes(&mut transaction).await?;
    let is_building: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT FROM article_search_indexes WHERE name = $1 AND state = 'building'
         )",
    )
    .bind(&lost.name)
    .fetch_one(&mut *transaction)
    .await?;
    if is_building {
        insert_new_index(&mut transaction, name, &lost.structure).await?;
    }
    transaction.commit().await
}

async fn insert_new_index(
    connection: &mut PgConnection,
    name: &str,
    structure: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_search_indexes
         SET state = 'retired', retired_at = now()
         WHERE state = 'building'",
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query("INSERT INTO article_search_indexes (name, structure) VALUES ($1, $2)")
        .bind(name)
        .bind(structure)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn replace_index(
    db: &PgPool,
    outdated: &SearchIndexRow,
    name: &str,
    structure: &str,
) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;
    lock_indexes(&mut transaction).await?;
    sqlx::query(
        "INSERT INTO article_search_indexes (name, structure)
         SELECT $1, $2
         WHERE EXISTS (
                 SELECT FROM article_search_indexes WHERE name = $3 AND state = 'active'
             )
             AND NOT EXISTS (SELECT FROM article_search_indexes WHERE state = 'building')",
    )
    .bind(name)
    .bind(structure)
    .bind(&outdated.name)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

pub(super) async fn retire_index(db: &PgPool, name: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_search_indexes
         SET state = 'retired', retired_at = now()
         WHERE name = $1 AND state <> 'retired'",
    )
    .bind(name)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn claim_index_build(
    db: &PgPool,
    name: &str,
    lease: Duration,
) -> Result<Option<SearchIndexRow>, sqlx::Error> {
    sqlx::query_as(
        "UPDATE article_search_indexes
         SET lease_expires_at = now() + make_interval(secs => $2)
         WHERE name = $1 AND state = 'building' AND lease_expires_at <= now()
         RETURNING name, structure, true AS is_building, last_article_id, indexed_version",
    )
    .bind(name)
    .bind(lease.as_secs_f64())
    .fetch_optional(db)
    .await
}

pub(super) async fn save_index_progress(
    db: &PgPool,
    index: &SearchIndexRow,
    last_article: ArticleId,
    indexed_version: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_search_indexes
         SET last_article_id = $3,
             indexed_version = greatest(indexed_version, $4),
             lease_expires_at = now()
         WHERE name = $1
             AND state = 'building'
             AND last_article_id IS NOT DISTINCT FROM $2",
    )
    .bind(&index.name)
    .bind(index.last_article_id)
    .bind(last_article)
    .bind(indexed_version)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn release_index_build(db: &PgPool, name: &str) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE article_search_indexes SET lease_expires_at = now() WHERE name = $1")
        .bind(name)
        .execute(db)
        .await?;
    Ok(())
}

pub(super) async fn activate_index(
    db: &PgPool,
    index: &SearchIndexRow,
    replaced: &[String],
) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;
    lock_indexes(&mut transaction).await?;
    sqlx::query(
        "INSERT INTO article_search_indexes (name, structure, state, retired_at)
         SELECT name, $2, 'retired', now()
         FROM unnest($1::text[]) AS replaced (name)
         ON CONFLICT (name) DO NOTHING",
    )
    .bind(replaced)
    .bind(&index.structure)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "UPDATE article_search_indexes
         SET state = 'retired', retired_at = now()
         WHERE state = 'active'
             AND EXISTS (
                 SELECT FROM article_search_indexes WHERE name = $1 AND state = 'building'
             )",
    )
    .bind(&index.name)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "UPDATE article_search_indexes
         SET state = 'active'
         WHERE name = $1 AND state = 'building'",
    )
    .bind(&index.name)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

async fn lock_indexes(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("LOCK TABLE article_search_indexes IN SHARE ROW EXCLUSIVE MODE")
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn list_deletable_indexes(
    db: &PgPool,
    grace_period: Duration,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT name
         FROM article_search_indexes
         WHERE state = 'retired' AND retired_at <= now() - make_interval(secs => $1)
         ORDER BY name",
    )
    .bind(grace_period.as_secs_f64())
    .fetch_all(db)
    .await
}

pub(super) async fn forget_index(db: &PgPool, name: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM article_search_indexes WHERE name = $1 AND state = 'retired'")
        .bind(name)
        .execute(db)
        .await?;
    Ok(())
}

pub(super) async fn find_last_search_version(db: &PgPool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT last_value FROM article_search_version_seq")
        .fetch_one(db)
        .await
}

// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::{Value, json};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::extraction::PreviewContent;
use crate::articles::{ArticleId, RevisionId};

#[derive(sqlx::FromRow)]
pub(super) struct StoredPreview {
    pub(super) article_id: ArticleId,
    pub(super) excerpt: Option<String>,
    pub(super) excerpt_truncated: bool,
    pub(super) image_media_id: Option<Uuid>,
    pub(super) image_alt: Option<String>,
    pub(super) image_crop: Option<Value>,
    pub(super) image_fit: Option<String>,
}

#[derive(sqlx::FromRow)]
pub(super) struct ServedHead {
    pub(super) head_revision_id: RevisionId,
    pub(super) search_version: i64,
}

pub(super) async fn store_head_preview(
    connection: &mut PgConnection,
    article: ArticleId,
    expected: Option<&ServedHead>,
    content: &PreviewContent,
) -> Result<bool, sqlx::Error> {
    let excerpt = content.excerpt.as_ref();
    let image = content.image.as_ref();
    let crop = image.and_then(|image| image.crop.as_ref()).map(
        |crop| json!({ "x": crop.x, "y": crop.y, "width": crop.width, "height": crop.height }),
    );
    let result = sqlx::query(
        "INSERT INTO article_previews (
             article_id, revision_id, search_version, excerpt, excerpt_truncated,
             image_media_id, image_alt, image_crop, image_fit
         )
         SELECT id, head_revision_id, search_version, $2, $3, $4, $5, $6, $7
         FROM articles
         WHERE id = $1
             AND ($8::uuid IS NULL OR (head_revision_id = $8 AND search_version = $9))
         ON CONFLICT (article_id) DO UPDATE
         SET revision_id = excluded.revision_id,
             search_version = excluded.search_version,
             excerpt = excluded.excerpt,
             excerpt_truncated = excluded.excerpt_truncated,
             image_media_id = excluded.image_media_id,
             image_alt = excluded.image_alt,
             image_crop = excluded.image_crop,
             image_fit = excluded.image_fit
         WHERE article_previews.search_version <= excluded.search_version",
    )
    .bind(article)
    .bind(excerpt.map(|excerpt| excerpt.text.as_str()))
    .bind(excerpt.is_some_and(|excerpt| excerpt.truncated))
    .bind(image.map(|image| image.media.as_uuid()))
    .bind(image.map(|image| image.alt.as_str()))
    .bind(crop)
    .bind(image.and_then(|image| image.fit).map(|_| "contain"))
    .bind(expected.map(|head| head.head_revision_id))
    .bind(expected.map(|head| head.search_version))
    .execute(connection)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn advance_search_version(
    connection: &mut PgConnection,
    article: ArticleId,
) -> Result<Option<(i64, i64)>, sqlx::Error> {
    sqlx::query_as(
        "WITH previous AS (
             SELECT search_version FROM articles WHERE id = $1 FOR UPDATE
         )
         UPDATE articles
         SET search_version = nextval('article_search_version_seq')
         FROM previous
         WHERE articles.id = $1
         RETURNING previous.search_version, articles.search_version",
    )
    .bind(article)
    .fetch_optional(connection)
    .await
}

pub(super) async fn carry_preview_forward(
    connection: &mut PgConnection,
    article: ArticleId,
    previous: i64,
    current: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_previews
         SET search_version = $3
         FROM articles
         WHERE article_previews.article_id = $1
             AND articles.id = article_previews.article_id
             AND article_previews.revision_id = articles.head_revision_id
             AND article_previews.search_version = $2",
    )
    .bind(article)
    .bind(previous)
    .bind(current)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn find_served_previews(
    executor: impl PgExecutor<'_>,
    served: &[(ArticleId, RevisionId)],
) -> Result<Vec<StoredPreview>, sqlx::Error> {
    let (articles, revisions): (Vec<Uuid>, Vec<Uuid>) = served
        .iter()
        .map(|(article, revision)| (article.as_uuid(), revision.as_uuid()))
        .unzip();
    sqlx::query_as(
        "SELECT previews.article_id, previews.excerpt, previews.excerpt_truncated,
                previews.image_media_id, previews.image_alt, previews.image_crop,
                previews.image_fit
         FROM unnest($1::uuid[], $2::uuid[]) AS served (article_id, revision_id)
         JOIN article_previews AS previews
             ON previews.article_id = served.article_id
            AND previews.revision_id = served.revision_id
         JOIN articles
             ON articles.id = previews.article_id
            AND articles.head_revision_id = previews.revision_id
            AND articles.search_version = previews.search_version",
    )
    .bind(articles)
    .bind(revisions)
    .fetch_all(executor)
    .await
}

pub(super) async fn find_stale_articles(
    executor: impl PgExecutor<'_>,
    after: Option<ArticleId>,
    limit: i64,
) -> Result<Vec<ArticleId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT articles.id
         FROM articles
         LEFT JOIN article_previews AS previews ON previews.article_id = articles.id
         WHERE ($1::uuid IS NULL OR articles.id > $1)
             AND (
                 previews.article_id IS NULL
                 OR previews.revision_id <> articles.head_revision_id
                 OR previews.search_version <> articles.search_version
             )
         ORDER BY articles.id
         LIMIT $2",
    )
    .bind(after)
    .bind(limit)
    .fetch_all(executor)
    .await
}

pub(super) async fn lock_served_head(
    connection: &mut PgConnection,
    article: ArticleId,
) -> Result<Option<(ServedHead, Value)>, sqlx::Error> {
    let head: Option<ServedHead> = sqlx::query_as(
        "SELECT head_revision_id, search_version FROM articles WHERE id = $1 FOR SHARE",
    )
    .bind(article)
    .fetch_optional(&mut *connection)
    .await?;
    let Some(head) = head else {
        return Ok(None);
    };
    let document: Value = sqlx::query_scalar(
        "SELECT document FROM article_revisions WHERE article_id = $1 AND id = $2",
    )
    .bind(article)
    .bind(head.head_revision_id)
    .fetch_one(connection)
    .await?;
    Ok(Some((head, document)))
}

// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    ArticleId, ArticleReference, RevisionId, changes::revision_kind, repository::ArticleHeadRow,
};
use crate::{
    accounts::IdentityId,
    licences::LicenceReference,
    moderation::utc_timestamp,
    pagination::{EXPORT_PAGE_SIZE, ExportPage, TimestampCursor},
};

#[derive(Serialize)]
pub(crate) struct ExportedRevision {
    id: RevisionId,
    kind: String,
    article: ArticleReference,
    parent_id: Option<RevisionId>,
    created_at: String,
    summary: String,
    summary_redacted: bool,
    licence: Option<LicenceReference>,
    path: String,
}

#[derive(sqlx::FromRow)]
struct RevisionRow {
    #[sqlx(flatten)]
    article: ArticleHeadRow,
    revision_id: RevisionId,
    kind: String,
    parent_revision_id: Option<RevisionId>,
    created_at: String,
    created_at_micros: i64,
    summary: String,
    summary_redacted: bool,
    licence_key: Option<String>,
    licence_terms_version: Option<String>,
}

impl From<RevisionRow> for ExportedRevision {
    fn from(row: RevisionRow) -> Self {
        Self {
            path: revision_path(row.article.id, row.revision_id),
            id: row.revision_id,
            kind: row.kind,
            article: ArticleReference::from(row.article),
            parent_id: row.parent_revision_id,
            created_at: row.created_at,
            summary: row.summary,
            summary_redacted: row.summary_redacted,
            licence: LicenceReference::from_stored(row.licence_key, row.licence_terms_version),
        }
    }
}

fn revision_path(article: ArticleId, revision: RevisionId) -> String {
    format!(
        "/api/v1/articles/{}/revisions/{}",
        article.as_uuid(),
        revision.as_uuid()
    )
}

pub(crate) async fn list_exported_revisions(
    pool: &PgPool,
    author: IdentityId,
    before: Option<TimestampCursor>,
) -> Result<ExportPage<ExportedRevision, TimestampCursor>, sqlx::Error> {
    let rows = sqlx::query_as(concat!(
        "SELECT articles.id, articles.head_revision_id, articles.slug, articles.language,
                articles.text_kind, articles.title, articles.title_redacted,
                revisions.id AS revision_id, revisions.parent_revision_id, ",
        revision_kind!(),
        " AS kind, ",
        utc_timestamp!("revisions.created_at"),
        " AS created_at,
                (extract(epoch FROM revisions.created_at) * 1000000)::int8 AS created_at_micros,
                revisions.summary, revisions.summary_redacted, revisions.licence_key,
                revisions.licence_terms_version
         FROM article_revisions AS revisions
         JOIN articles ON articles.id = revisions.article_id
         WHERE revisions.author_identity_id = $1
             AND (revisions.created_at, revisions.id) < (
                 COALESCE('epoch'::timestamptz + $2 * interval '1 microsecond', 'infinity'),
                 $3
             )
         ORDER BY revisions.created_at DESC, revisions.id DESC
         LIMIT $4"
    ))
    .bind(author)
    .bind(before.map(|cursor| cursor.micros))
    .bind(before.map_or(Uuid::max(), |cursor| cursor.id))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    let page = ExportPage::from_rows(rows, |row: &RevisionRow| TimestampCursor {
        micros: row.created_at_micros,
        id: row.revision_id.as_uuid(),
    });
    Ok(page.map(ExportedRevision::from))
}

// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use serde_json::value::RawValue;
use sqlx::{PgConnection, PgPool, types::Json};
use uuid::Uuid;

use super::{DraftId, DraftKind};
use crate::{
    accounts::IdentityId,
    articles::{ArticleId, may_draft_hold_redacted_content},
    moderation::utc_timestamp,
    pagination::ExportPage,
};

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ExportedDraft {
    id: DraftId,
    #[sqlx(try_from = "String")]
    kind: DraftKind,
    article_id: Option<ArticleId>,
    base_revision_id: Option<Uuid>,
    slug: Option<String>,
    title: Option<String>,
    language: String,
    text_kind: Option<String>,
    created_at: String,
    updated_at: String,
    document: Option<Json<Box<RawValue>>>,
}

#[derive(sqlx::FromRow)]
struct DraftSubject {
    draft_id: DraftId,
    #[sqlx(try_from = "String")]
    kind: DraftKind,
    subject_id: Option<Uuid>,
}

pub(crate) async fn read_exported_draft(
    pool: &PgPool,
    owner: IdentityId,
    before: Option<DraftId>,
) -> Result<ExportPage<ExportedDraft, DraftId>, sqlx::Error> {
    let mut connection = pool.acquire().await?;
    let Some(DraftSubject {
        draft_id,
        kind,
        subject_id,
    }) = find_next_draft(&mut connection, owner, before).await?
    else {
        return Ok(ExportPage {
            entries: Vec::new(),
            next: None,
        });
    };
    let is_withheld = match subject_id {
        Some(subject) => {
            may_draft_hold_redacted_content(
                &mut connection,
                kind.as_str(),
                subject,
                draft_id.as_uuid(),
            )
            .await?
        }
        None => false,
    };
    let draft = load_draft(&mut connection, owner, draft_id, !is_withheld).await?;
    Ok(ExportPage {
        entries: draft.into_iter().collect(),
        next: Some(draft_id),
    })
}

async fn find_next_draft(
    connection: &mut PgConnection,
    owner: IdentityId,
    before: Option<DraftId>,
) -> Result<Option<DraftSubject>, sqlx::Error> {
    sqlx::query_as(
        "SELECT document_drafts.id AS draft_id,
                document_drafts.kind,
                CASE WHEN document_drafts.kind = 'profile' THEN document_drafts.owner_id
                    ELSE COALESCE(article_drafts.article_id, sources.article_id)
                END AS subject_id
         FROM document_drafts
         LEFT JOIN article_drafts ON article_drafts.draft_id = document_drafts.id
         LEFT JOIN article_revisions AS sources
             ON sources.id = article_drafts.translation_source_revision_id
         WHERE document_drafts.owner_id = $1 AND document_drafts.id < $2
         ORDER BY document_drafts.id DESC
         LIMIT 1",
    )
    .bind(owner)
    .bind(before.map_or(Uuid::max(), |draft| draft.as_uuid()))
    .fetch_optional(connection)
    .await
}

async fn load_draft(
    connection: &mut PgConnection,
    owner: IdentityId,
    draft: DraftId,
    with_content: bool,
) -> Result<Option<ExportedDraft>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT document_drafts.id, document_drafts.kind, article_drafts.article_id,
                COALESCE(article_drafts.base_revision_id, profile_drafts.base_revision_id)
                    AS base_revision_id,
                CASE WHEN $3 THEN article_drafts.proposed_slug END AS slug,
                CASE WHEN $3 THEN document_drafts.title END AS title,
                COALESCE(
                    article_drafts.language, articles.language, profile_drafts.language, 'und'
                ) AS language,
                CASE WHEN article_drafts.draft_id IS NOT NULL AND article_drafts.article_id IS NULL
                    THEN COALESCE(article_drafts.text_kind, source_articles.text_kind, 'article')
                END AS text_kind, ",
        utc_timestamp!("document_drafts.created_at"),
        " AS created_at, ",
        utc_timestamp!("document_drafts.updated_at"),
        " AS updated_at,
                CASE WHEN $3 THEN document_drafts.document END AS document
         FROM document_drafts
         LEFT JOIN article_drafts ON article_drafts.draft_id = document_drafts.id
         LEFT JOIN articles ON articles.id = article_drafts.article_id
         LEFT JOIN article_revisions AS sources
             ON sources.id = article_drafts.translation_source_revision_id
         LEFT JOIN articles AS source_articles ON source_articles.id = sources.article_id
         LEFT JOIN profile_drafts ON profile_drafts.draft_id = document_drafts.id
         WHERE document_drafts.id = $1 AND document_drafts.owner_id = $2"
    ))
    .bind(draft)
    .bind(owner)
    .bind(with_content)
    .fetch_optional(connection)
    .await
}

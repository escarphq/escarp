// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    ChangeOutcome, Comparison, ComparisonLimits, Document, IdMapping, compare_documents, remap_ids,
};
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor, PgPool};

use crate::{
    articles::{
        ArticleId, ArticleLookup, FindArticleError, RevisionId, RevisionMetadata,
        StoredDocumentError, TextKind,
        redaction_guard::load_stored_mappings,
        repository::{self, ArticleHeadRow, ArticleRevisionRow},
        service::{parse_stored_document, stored_size},
    },
    content_language::ContentLanguage,
    document_reads::{DocumentReads, OwnedDocumentReadPermit},
};

const COMPARISON_LIMITS: ComparisonLimits = ComparisonLimits {
    changes: 2_000,
    bytes: 4 * 1024 * 1024,
};
const BEGIN_READ_SNAPSHOT: &str = "BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComparedArticle {
    pub id: ArticleId,
    pub language: ContentLanguage,
    pub slug: String,
    pub title: String,
    pub title_redacted: bool,
    pub text_kind: TextKind,
}

impl From<ArticleHeadRow> for ComparedArticle {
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

#[derive(Debug, Clone, PartialEq)]
pub struct RevisionComparison {
    pub article: ComparedArticle,
    pub from: Option<RevisionMetadata>,
    pub to: RevisionMetadata,
    pub comparison: Comparison,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevertPreview {
    pub article: ComparedArticle,
    pub head: RevisionId,
    pub outcomes: Vec<ChangeOutcome>,
}

pub async fn compare_revisions(
    db: &PgPool,
    reads: &DocumentReads,
    lookup: &ArticleLookup,
    from: Option<RevisionId>,
    to: RevisionId,
) -> Result<(RevisionComparison, OwnedDocumentReadPermit), FindArticleError> {
    let newer = find_revision_row(db, lookup, to).await?;
    let mut bytes = stored_size(newer.document_bytes);
    let from = from.or(RevisionMetadata::from(newer.revision).parent_id);
    if let Some(from) = from {
        let older = find_revision_row(db, lookup, from).await?;
        bytes = bytes.saturating_add(stored_size(older.document_bytes));
    }

    let analysis = reads.begin_comparison().await?;
    let permit = reads.reserve_owned(bytes).await?;
    let mut snapshot = db.begin_with(BEGIN_READ_SNAPSHOT).await?;
    let article = repository::find_article_head(&mut snapshot, lookup)
        .await?
        .ok_or(FindArticleError::NotFound)?;
    let to_metadata = load_revision_metadata(&mut snapshot, lookup, to).await?;
    let from_metadata = match from {
        Some(from) => Some(load_revision_metadata(&mut snapshot, lookup, from).await?),
        None => None,
    };
    let stored = load_documents(&mut snapshot, article.id, &[Some(to), from]).await?;
    snapshot.commit().await?;

    let (comparison, permit) = tokio::task::spawn_blocking(move || {
        let _analysis = analysis;
        let mut documents = stored.parse()?.into_iter();
        let to = documents.next().flatten();
        let from = documents.next().flatten();
        let comparison = to.map(|to| compare_documents(from.as_ref(), &to, COMPARISON_LIMITS));
        Ok::<_, StoredDocumentError>((comparison, permit))
    })
    .await
    .map_err(|error| sqlx::Error::Io(std::io::Error::other(error)))??;
    let comparison = comparison.ok_or(FindArticleError::NotFound)?;
    Ok((
        RevisionComparison {
            article: ComparedArticle::from(article),
            from: from_metadata,
            to: to_metadata,
            comparison,
        },
        permit,
    ))
}

async fn find_revision_row(
    executor: impl PgExecutor<'_>,
    article: &ArticleLookup,
    revision: RevisionId,
) -> Result<ArticleRevisionRow, FindArticleError> {
    repository::find_article_revision(executor, article, Some(revision))
        .await?
        .ok_or(FindArticleError::NotFound)
}

async fn load_revision_metadata(
    connection: &mut PgConnection,
    article: &ArticleLookup,
    revision: RevisionId,
) -> Result<RevisionMetadata, FindArticleError> {
    let row = find_revision_row(connection, article, revision).await?;
    Ok(RevisionMetadata::from(row.revision))
}

pub(super) struct StoredDocuments {
    documents: Vec<Option<(RevisionId, Value)>>,
    mappings: Vec<IdMapping>,
}

impl StoredDocuments {
    pub(super) fn parse(self) -> Result<Vec<Option<Document>>, StoredDocumentError> {
        let Self {
            documents,
            mappings,
        } = self;
        documents
            .into_iter()
            .map(|stored| {
                stored
                    .map(|(revision, stored)| {
                        let stored = mappings
                            .iter()
                            .fold(stored, |document, mapping| remap_ids(&document, mapping));
                        parse_stored_document(revision, stored)
                    })
                    .transpose()
            })
            .collect()
    }
}

pub(super) async fn load_documents(
    connection: &mut PgConnection,
    article: ArticleId,
    revisions: &[Option<RevisionId>],
) -> Result<StoredDocuments, sqlx::Error> {
    let mappings = load_stored_mappings(&mut *connection, "article", article.as_uuid()).await?;
    let mut documents = Vec::with_capacity(revisions.len());
    for revision in revisions {
        documents.push(match revision {
            Some(revision) => Some((
                *revision,
                repository::load_revision_document(&mut *connection, *revision).await?,
            )),
            None => None,
        });
    }
    Ok(StoredDocuments {
        documents,
        mappings,
    })
}

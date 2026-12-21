// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use axum::{
    Router,
    extract::{
        Path, Query, Request, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::HeaderMap,
    response::Response,
    routing::get,
};
use rhemon_core::document::{
    Aspect, Change, ChangeAction, ChangeId, ChangeTarget, ConflictReason, RevertStatus,
    SectionReference, TextSegment,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::{
    RevertPreview, RevertRequest, RevisionComparison, compare_revisions, prepare_revert,
    preview_revert, publish_revert, service::ComparedArticle,
};
use crate::{
    accounts::CsrfProtectedSession,
    articles::{
        ArticleId, ArticleLookup, Publication, RevisionId, TextKind, check_publishing_allowance,
        handlers::{
            parse_article_path, parse_page_query, parse_summary, read_write_request,
            respond_published, respond_with_article_json,
        },
        responses::RevisionResponse,
    },
    caching::respond_with_revalidated_json,
    content_language::ContentLanguage,
    error::ApiError,
    licences::LicenceReference,
    state::AppState,
};

const MAX_SELECTED_CHANGES: usize = 10_000;

pub(in crate::articles) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/articles/{article}/comparison",
            get(show_comparison),
        )
        .route(
            "/api/v1/articles/{article}/revisions/{revision}/revert",
            get(show_revert_preview).post(revert_article_revision),
        )
}

#[derive(Serialize)]
struct ComparedArticleResponse<'a> {
    id: ArticleId,
    language: ContentLanguage,
    slug: &'a str,
    title: &'a str,
    title_redacted: bool,
    text_kind: TextKind,
}

impl<'a> From<&'a ComparedArticle> for ComparedArticleResponse<'a> {
    fn from(article: &'a ComparedArticle) -> Self {
        Self {
            id: article.id,
            language: article.language,
            slug: &article.slug,
            title: &article.title,
            title_redacted: article.title_redacted,
            text_kind: article.text_kind,
        }
    }
}

#[derive(Serialize)]
struct ChangeResponse<'a> {
    id: String,
    target: &'static str,
    target_id: Option<Uuid>,
    aspect: &'static str,
    action: ChangeAction,
    node_type: Option<&'a str>,
    section: Option<&'a SectionReference>,
    before: Option<&'a Value>,
    after: Option<&'a Value>,
    text: Option<&'a [TextSegment]>,
    truncated: bool,
}

impl<'a> From<&'a Change> for ChangeResponse<'a> {
    fn from(change: &'a Change) -> Self {
        let (target, target_id) = match change.id.target() {
            ChangeTarget::Node(id) => ("node", Some(id.as_uuid())),
            ChangeTarget::Source(id) => ("source", Some(id.as_uuid())),
            ChangeTarget::Document => ("document", None),
        };
        Self {
            id: change.id.to_string(),
            target,
            target_id,
            aspect: Aspect::as_str(change.id.aspect()),
            action: change.action,
            node_type: change.node_type.as_deref(),
            section: change.section.as_ref(),
            before: change.before.as_ref(),
            after: change.after.as_ref(),
            text: change.text.as_deref(),
            truncated: change.truncated,
        }
    }
}

#[derive(Serialize)]
struct ComparisonResponse<'a> {
    article: ComparedArticleResponse<'a>,
    from: Option<RevisionResponse<'a>>,
    to: RevisionResponse<'a>,
    changes: Vec<ChangeResponse<'a>>,
    truncated: bool,
}

impl<'a> From<&'a RevisionComparison> for ComparisonResponse<'a> {
    fn from(comparison: &'a RevisionComparison) -> Self {
        Self {
            article: ComparedArticleResponse::from(&comparison.article),
            from: comparison.from.as_ref().map(RevisionResponse::from),
            to: RevisionResponse::from(&comparison.to),
            changes: comparison
                .comparison
                .changes
                .iter()
                .map(ChangeResponse::from)
                .collect(),
            truncated: comparison.comparison.truncated,
        }
    }
}

#[derive(Serialize)]
struct OutcomeResponse {
    id: String,
    status: &'static str,
    reason: Option<ConflictReason>,
}

#[derive(Serialize)]
struct RevertPreviewResponse<'a> {
    article: ComparedArticleResponse<'a>,
    base_revision_id: RevisionId,
    changes: Vec<OutcomeResponse>,
}

impl<'a> From<&'a RevertPreview> for RevertPreviewResponse<'a> {
    fn from(preview: &'a RevertPreview) -> Self {
        Self {
            article: ComparedArticleResponse::from(&preview.article),
            base_revision_id: preview.head,
            changes: preview
                .outcomes
                .iter()
                .map(|outcome| {
                    let (status, reason) = match outcome.status {
                        RevertStatus::Applicable => ("applicable", None),
                        RevertStatus::Unchanged => ("unchanged", None),
                        RevertStatus::Conflict(reason) => ("conflict", Some(reason)),
                    };
                    OutcomeResponse {
                        id: outcome.id.to_string(),
                        status,
                        reason,
                    }
                })
                .collect(),
        }
    }
}

#[derive(Deserialize)]
struct ComparisonQuery {
    from: Option<Uuid>,
    to: Uuid,
}

async fn show_comparison(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<ComparisonQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    let Query(query) = parse_page_query(query)?;
    let (comparison, _read) = compare_revisions(
        &state.db,
        &state.document_reads,
        &article,
        query.from.map(RevisionId::from),
        RevisionId::from(query.to),
    )
    .await?;
    respond_with_article_json(
        &headers,
        &article,
        comparison.article.language,
        &comparison.article.slug,
        &ComparisonResponse::from(&comparison),
    )
}

fn parse_revision_path(
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<(ArticleLookup, RevisionId), ApiError> {
    let Path((article, revision)) = path.map_err(|_| ApiError::NotFound)?;
    let article = ArticleLookup::parse(&article).ok_or(ApiError::NotFound)?;
    let revision = Uuid::try_parse(&revision).map_err(|_| ApiError::NotFound)?;
    Ok((article, RevisionId::from(revision)))
}

async fn show_revert_preview(
    State(state): State<AppState>,
    path: Result<Path<(String, String)>, PathRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let (article, revision) = parse_revision_path(path)?;
    let preview = preview_revert(&state.db, &state.document_reads, &article, revision).await?;
    respond_with_revalidated_json(&headers, &RevertPreviewResponse::from(&preview))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevertRevisionRequest {
    base_revision_id: Uuid,
    changes: Option<Vec<String>>,
    #[serde(default)]
    summary: String,
    licence: Option<LicenceReference>,
}

fn parse_changes(changes: &[String]) -> Result<BTreeSet<ChangeId>, ApiError> {
    let invalid = || {
        ApiError::invalid_request(
            "invalid_changes",
            "changes must contain at least one id of the comparison of this revision",
        )
    };
    if changes.is_empty() || changes.len() > MAX_SELECTED_CHANGES {
        return Err(invalid());
    }
    changes
        .iter()
        .map(|change| change.parse().map_err(|_| invalid()))
        .collect()
}

async fn revert_article_revision(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    path: Result<Path<(String, String)>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let (article, revision) = parse_revision_path(path)?;
    check_publishing_allowance(
        &state.db,
        session.user_id,
        Publication::Revision,
        &state.articles.limits,
    )
    .await?;
    let request: RevertRevisionRequest =
        read_write_request(request, &state, "base_revision_id, changes and summary").await?;
    let summary = parse_summary(&request.summary)?;
    let changes = request.changes.as_deref().map(parse_changes).transpose()?;

    let prepared = prepare_revert(
        &state.db,
        &state.document_reads,
        &article,
        revision,
        RevisionId::from(request.base_revision_id),
        changes,
    )
    .await?;
    let _document_write = state.articles.begin_document_write()?;
    let published = publish_revert(
        &state.db,
        prepared,
        RevertRequest {
            article: &article,
            author: session.user_id,
            summary: &summary,
            licence: request.licence.as_ref(),
        },
        &state.articles.limits,
    )
    .await?;
    tracing::info!(
        article_id = %published.article_id.as_uuid(),
        revision_id = %published.revision_id.as_uuid(),
        reverted_revision_id = %revision.as_uuid(),
        "article revision reverted"
    );

    respond_published(&state, published.article_id, published.revision_id).await
}

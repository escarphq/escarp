// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Router,
    extract::{
        Path, Query, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::HeaderMap,
    response::Response,
    routing::get,
};
use serde::Serialize;
use uuid::Uuid;

use super::{
    LanguageAddressChange, LanguageAddressChangeId, LanguageAddressChangePage,
    LanguageAddressEvent, list_language_address_changes,
};
use crate::{
    articles::{
        ArticleId, RevisionId, TextKind, TranslationAction,
        handlers::{
            PageQuery, parse_article_path, parse_page_query, parse_page_size,
            respond_with_article_json,
        },
        responses::AuthorResponse,
        translations::TranslatedArticleResponse,
    },
    content_language::ContentLanguage,
    error::ApiError,
    state::AppState,
};

pub(in crate::articles) fn routes() -> Router<AppState> {
    Router::new().route(
        "/api/v1/articles/{article}/language-address-changes",
        get(show_language_address_changes),
    )
}

#[derive(Serialize)]
#[serde(untagged)]
enum LanguageAddressEventResponse<'a> {
    Address {
        kind: &'static str,
        previous_language: ContentLanguage,
        previous_address_id: Option<Uuid>,
        previous_slug: Option<&'a str>,
        language: ContentLanguage,
        address_id: Option<Uuid>,
        slug: Option<&'a str>,
        reason: Option<&'a str>,
        reason_redacted: bool,
    },
    Translation {
        kind: TranslationAction,
        article: TranslatedArticleResponse<'a>,
        linked_article: Option<TranslatedArticleResponse<'a>>,
    },
    TextKind {
        kind: &'static str,
        previous_text_kind: TextKind,
        text_kind: TextKind,
        after_revision_id: RevisionId,
    },
}

impl<'a> From<&'a LanguageAddressEvent> for LanguageAddressEventResponse<'a> {
    fn from(event: &'a LanguageAddressEvent) -> Self {
        match event {
            LanguageAddressEvent::Address {
                previous_language,
                language,
                previous_address_id,
                address_id,
                previous_slug,
                slug,
                reason,
                reason_redacted,
            } => Self::Address {
                kind: "address",
                previous_language: *previous_language,
                previous_address_id: *previous_address_id,
                previous_slug: previous_slug.as_deref(),
                language: *language,
                address_id: *address_id,
                slug: slug.as_deref(),
                reason: reason.as_deref(),
                reason_redacted: *reason_redacted,
            },
            LanguageAddressEvent::Translation {
                action,
                article,
                linked_article,
            } => Self::Translation {
                kind: *action,
                article: TranslatedArticleResponse::from(article),
                linked_article: linked_article.as_ref().map(TranslatedArticleResponse::from),
            },
            LanguageAddressEvent::TextKind {
                previous_text_kind,
                text_kind,
                after_revision_id,
            } => Self::TextKind {
                kind: "text_kind",
                previous_text_kind: *previous_text_kind,
                text_kind: *text_kind,
                after_revision_id: *after_revision_id,
            },
        }
    }
}

#[derive(Serialize)]
struct LanguageAddressChangeResponse<'a> {
    id: LanguageAddressChangeId,
    #[serde(flatten)]
    event: LanguageAddressEventResponse<'a>,
    changed_by: Option<AuthorResponse<'a>>,
    created_at: &'a str,
}

impl<'a> From<&'a LanguageAddressChange> for LanguageAddressChangeResponse<'a> {
    fn from(change: &'a LanguageAddressChange) -> Self {
        Self {
            id: change.id,
            event: LanguageAddressEventResponse::from(&change.event),
            changed_by: change
                .actor_id
                .zip(change.actor_username.as_deref())
                .zip(change.actor_kind)
                .map(|((id, username), kind)| AuthorResponse { id, username, kind }),
            created_at: &change.created_at,
        }
    }
}

#[derive(Serialize)]
struct LanguageAddressChangeListResponse<'a> {
    id: ArticleId,
    slug: &'a str,
    language: ContentLanguage,
    changes: Vec<LanguageAddressChangeResponse<'a>>,
    next_cursor: Option<LanguageAddressChangeId>,
}

impl<'a> From<&'a LanguageAddressChangePage> for LanguageAddressChangeListResponse<'a> {
    fn from(page: &'a LanguageAddressChangePage) -> Self {
        Self {
            id: page.article_id,
            slug: &page.slug,
            language: page.language,
            changes: page
                .changes
                .iter()
                .map(LanguageAddressChangeResponse::from)
                .collect(),
            next_cursor: page.next_cursor,
        }
    }
}

async fn show_language_address_changes(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<PageQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    let Query(query) = parse_page_query(query)?;
    let cursor = query
        .cursor
        .map(|cursor| Uuid::try_parse(&cursor).map(LanguageAddressChangeId::from))
        .transpose()
        .map_err(|_| {
            ApiError::invalid_request(
                "invalid_cursor",
                "cursor must be a value returned as next_cursor",
            )
        })?;
    let page_size = parse_page_size(query.limit.as_deref())?;

    let page = list_language_address_changes(&state.db, &article, cursor, page_size).await?;
    respond_with_article_json(
        &headers,
        &article,
        page.language,
        &page.slug,
        &LanguageAddressChangeListResponse::from(&page),
    )
}

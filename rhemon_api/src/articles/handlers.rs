// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Extension, Json, Router,
    extract::{
        FromRequest, Path, Query, Request, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{CACHE_CONTROL, LOCATION},
    },
    response::{IntoResponse, Response},
    routing::{get, post},
};
use rhemon_core::document::Document;
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::Value;
use uuid::Uuid;

use super::{
    ArticleCursor, ArticleId, ArticleLookup, ArticleRevision, ArticleSlug, NewArticle, PageSize,
    Publication, Publisher, RandomArticle, RedactionGeneration, RevisionId, RevisionSummary,
    addresses, changes, check_bot_publishing_allowance, check_publishing_allowance,
    check_restore_allowance, check_restore_preconditions, comparisons, discussions,
    errors::{reject_document, reject_request_body},
    find_article, find_article_redaction_generation, find_random_article, find_revision,
    language_address_history, languages, licence_consents, list_articles, list_revisions,
    notifications,
    previews::load_previews,
    protections,
    responses::{
        ArticleListResponse, ArticleResponse, RandomArticleResponse, RevisionListResponse,
    },
    restore_revision, search,
    service::{find_published_revision, publish_new_article, publish_revision_as},
    text_kinds::{self, parse_requested_text_kind},
    translations, watchlist,
};
use crate::{
    accounts::{
        BotPrincipal, BotWrite, Contributor, ContributorSession, CurrentSession, IdentityId,
    },
    caching::{respond_with_public_json, respond_with_revalidated_json},
    content_language::{ContentLanguage, parse_language_filter, parse_requested_language},
    error::ApiError,
    licences::LicenceReference,
    pagination::TimestampCursor,
    request_bodies::ReceivedBody,
    state::AppState,
};

const MAX_WRITE_REQUEST_BYTES: usize = 8 * 1024 * 1024;
const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");
const PRIVATE_NO_STORE: HeaderValue = HeaderValue::from_static("private, no-store");
const PREVIEW_INCLUDE: &str = "preview";

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/articles",
            get(list_published_articles).post(create_article_from_request),
        )
        .route("/api/v1/articles/random", get(get_random_article))
        .route("/api/v1/articles/{article}", get(get_article))
        .route(
            "/api/v1/articles/{article}/redaction-generation",
            get(get_redaction_generation),
        )
        .route(
            "/api/v1/articles/{article}/revisions",
            get(list_article_revisions).post(publish_article_revision),
        )
        .route(
            "/api/v1/articles/{article}/revisions/{revision}",
            get(get_article_revision),
        )
        .route(
            "/api/v1/articles/{article}/revisions/{revision}/restore",
            post(restore_article_revision),
        )
        .merge(addresses::routes())
        .merge(changes::routes())
        .merge(comparisons::routes())
        .merge(discussions::routes())
        .merge(language_address_history::routes())
        .merge(languages::routes())
        .merge(licence_consents::routes())
        .merge(notifications::routes())
        .merge(protections::routes())
        .merge(search::routes())
        .merge(text_kinds::routes())
        .merge(translations::routes())
        .merge(watchlist::routes())
}

#[derive(Deserialize)]
pub(super) struct PageQuery {
    pub(super) cursor: Option<String>,
    pub(super) limit: Option<String>,
}

#[derive(Deserialize)]
struct ArticleListQuery {
    language: Option<String>,
    cursor: Option<String>,
    limit: Option<String>,
    include: Option<String>,
}

#[derive(Deserialize)]
struct RandomArticleQuery {
    language: Option<String>,
}

#[derive(Deserialize)]
struct CreateArticleRequest {
    slug: String,
    language: Option<String>,
    text_kind: Option<String>,
    #[serde(default, deserialize_with = "deserialize_present")]
    translation_source_revision_id: Option<Value>,
    #[serde(default)]
    summary: String,
    document: Value,
    licence: Option<LicenceReference>,
}

#[derive(Deserialize)]
struct PublishRevisionRequest {
    base_revision_id: Uuid,
    #[serde(default, deserialize_with = "deserialize_present")]
    language: Option<Value>,
    #[serde(default)]
    summary: String,
    document: Value,
    licence: Option<LicenceReference>,
    redaction_generation: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestoreRevisionRequest {
    base_revision_id: Uuid,
    #[serde(default)]
    summary: String,
    licence: Option<LicenceReference>,
}

fn deserialize_present<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

pub(super) fn parse_article_path(
    article: Result<Path<String>, PathRejection>,
) -> Result<ArticleLookup, ApiError> {
    let Path(article) = article.map_err(|_| ApiError::NotFound)?;
    ArticleLookup::parse(&article).ok_or(ApiError::NotFound)
}

pub(super) fn respond_with_article_json(
    headers: &HeaderMap,
    requested: &ArticleLookup,
    language: ContentLanguage,
    slug: &str,
    value: &impl Serialize,
) -> Result<Response, ApiError> {
    if requested.is_address(language, slug) {
        return respond_with_public_json(headers, value);
    }
    respond_with_revalidated_json(headers, value)
}

async fn get_article(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let lookup = parse_article_path(path)?;
    let (article, _read) = find_article(&state.db, &state.document_reads, &lookup).await?;
    respond_with_article_json(
        &headers,
        &lookup,
        article.language,
        &article.slug,
        &ArticleResponse::from(&article),
    )
}

#[derive(Serialize)]
struct RedactionGenerationResponse {
    redaction_generation: RedactionGeneration,
}

async fn get_redaction_generation(
    State(state): State<AppState>,
    bot: Option<Extension<BotPrincipal>>,
    session: Option<CurrentSession>,
    path: Result<Path<String>, PathRejection>,
) -> Result<Response, ApiError> {
    if bot.is_none() && session.is_none() {
        return Err(ApiError::unauthenticated(
            "unauthenticated",
            "a valid session or bot token is required",
        ));
    }
    let lookup = parse_article_path(path)?;
    let redaction_generation = find_article_redaction_generation(&state.db, &lookup).await?;
    Ok((
        [(CACHE_CONTROL, PRIVATE_NO_STORE)],
        Json(RedactionGenerationResponse {
            redaction_generation,
        }),
    )
        .into_response())
}

async fn get_article_revision(
    State(state): State<AppState>,
    path: Result<Path<(String, String)>, PathRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let Path((article, revision)) = path.map_err(|_| ApiError::NotFound)?;
    let lookup = ArticleLookup::parse(&article).ok_or(ApiError::NotFound)?;
    let revision = Uuid::try_parse(&revision)
        .map(RevisionId::from)
        .map_err(|_| ApiError::NotFound)?;
    let (article, _read) =
        find_revision(&state.db, &state.document_reads, &lookup, revision).await?;
    respond_with_article_json(
        &headers,
        &lookup,
        article.language,
        &article.slug,
        &ArticleResponse::from(&article),
    )
}

async fn list_article_revisions(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<PageQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    let Query(query) = parse_page_query(query)?;
    let cursor = query
        .cursor
        .map(|cursor| Uuid::try_parse(&cursor).map(RevisionId::from))
        .transpose()
        .map_err(|_| {
            ApiError::invalid_request("invalid_cursor", "cursor must be a revision identifier")
        })?;
    let page_size = parse_page_size(query.limit.as_deref())?;

    let page = list_revisions(&state.db, &article, cursor, page_size).await?;
    respond_with_article_json(
        &headers,
        &article,
        page.language,
        &page.slug,
        &RevisionListResponse::from(&page),
    )
}

async fn list_published_articles(
    State(state): State<AppState>,
    query: Result<Query<ArticleListQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let Query(query) = parse_page_query(query)?;
    let language = parse_language_filter(query.language.as_deref())?;
    let cursor = query
        .cursor
        .as_deref()
        .map(ArticleCursor::parse)
        .transpose()
        .map_err(|error| ApiError::invalid_request("invalid_cursor", error))?;
    let page_size = parse_page_size(query.limit.as_deref())?;
    let includes_previews = match query.include.as_deref() {
        None => false,
        Some(PREVIEW_INCLUDE) => true,
        Some(_) => {
            return Err(ApiError::invalid_request(
                "invalid_query",
                "include must be preview",
            ));
        }
    };

    let page = list_articles(&state.db, language.as_ref(), cursor, page_size)
        .await
        .map_err(ApiError::internal)?;
    if !includes_previews {
        return respond_with_public_json(&headers, &ArticleListResponse::from(&page));
    }
    let previews = load_previews(&state.db, &page)
        .await
        .map_err(ApiError::internal)?;
    respond_with_public_json(
        &headers,
        &ArticleListResponse::with_previews(&page, &previews),
    )
}

async fn get_random_article(
    State(state): State<AppState>,
    query: Result<Query<RandomArticleQuery>, QueryRejection>,
) -> Response {
    let response = match pick_random_article(&state, query).await {
        Ok(article) => Json(RandomArticleResponse::from(&article)).into_response(),
        Err(error) => error.into_response(),
    };
    ([(CACHE_CONTROL, NO_STORE)], response).into_response()
}

async fn pick_random_article(
    state: &AppState,
    query: Result<Query<RandomArticleQuery>, QueryRejection>,
) -> Result<RandomArticle, ApiError> {
    let Query(query) = parse_page_query(query)?;
    let language = parse_language_filter(query.language.as_deref())?;
    find_random_article(&state.db, language.as_ref())
        .await
        .map_err(ApiError::internal)?
        .ok_or(ApiError::NotFound)
}

pub(super) fn parse_page_query<T>(
    query: Result<Query<T>, QueryRejection>,
) -> Result<Query<T>, ApiError> {
    query.map_err(|_| {
        ApiError::invalid_request("invalid_query", "the query parameters are malformed")
    })
}

pub(super) fn parse_page_size(limit: Option<&str>) -> Result<PageSize, ApiError> {
    PageSize::parse(limit).map_err(|error| ApiError::invalid_request("invalid_limit", error))
}

pub(super) fn parse_timestamp_cursor(
    cursor: Option<&str>,
) -> Result<Option<TimestampCursor>, ApiError> {
    cursor
        .map(|cursor| {
            TimestampCursor::parse(cursor).ok_or_else(|| {
                ApiError::invalid_request(
                    "invalid_cursor",
                    "cursor must be a value returned as next_cursor",
                )
            })
        })
        .transpose()
}

async fn create_article_from_request(
    State(state): State<AppState>,
    contributor: Contributor,
    request: Request,
) -> Result<Response, ApiError> {
    let bot_write = admit_contributor(&state, &contributor, Publication::Article).await?;
    let expected = "slug, language, text_kind, summary and document";
    let body =
        receive_write_body(&state, request, contributor.responsible_account(), expected).await?;
    let _bot_document_write = bot_write
        .as_ref()
        .map(BotWrite::begin_document_write)
        .transpose()?;
    let _document_write = state.articles.begin_document_write()?;
    let request: CreateArticleRequest = body.parse_json(expected)?;
    if request.translation_source_revision_id.is_some() {
        return Err(ApiError::invalid_request(
            "invalid_request_body",
            "translations are published through drafts",
        ));
    }
    let slug = ArticleSlug::parse_for_claim(&request.slug)
        .map_err(|error| ApiError::invalid_request("invalid_slug", error))?;
    let language = request
        .language
        .as_deref()
        .map(parse_requested_language)
        .transpose()?
        .unwrap_or(ContentLanguage::UNDETERMINED);
    let text_kind = request
        .text_kind
        .as_deref()
        .map(parse_requested_text_kind)
        .transpose()?
        .unwrap_or_default();
    let summary = parse_contributed_summary(&contributor, &request.summary)?;
    let document = parse_document(request.document)?;

    let published = publish_new_article(
        &state.db,
        &NewArticle {
            publisher: publisher(&state, &contributor),
            slug: &slug,
            language,
            text_kind: Some(text_kind),
            document: &document,
            summary: &summary,
            translation_source: None,
            licence: request.licence.as_ref(),
            redaction_generation: RedactionGeneration::default(),
        },
    )
    .await?;
    drop(document);
    tracing::info!(
        article_id = %published.article_id.as_uuid(),
        revision_id = %published.revision_id.as_uuid(),
        "article created"
    );

    respond_published(&state, published.article_id, published.revision_id).await
}

async fn publish_article_revision(
    State(state): State<AppState>,
    contributor: Contributor,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    let bot_write = admit_contributor(&state, &contributor, Publication::Revision).await?;
    let expected = "base_revision_id, summary and document";
    let body =
        receive_write_body(&state, request, contributor.responsible_account(), expected).await?;
    let _bot_document_write = bot_write
        .as_ref()
        .map(BotWrite::begin_document_write)
        .transpose()?;
    let _document_write = state.articles.begin_document_write()?;
    let request: PublishRevisionRequest = body.parse_json(expected)?;
    if request.language.is_some() {
        return Err(ApiError::invalid_request(
            "invalid_request_body",
            "a revision cannot change the language of its article",
        ));
    }
    let summary = parse_contributed_summary(&contributor, &request.summary)?;
    let document = parse_document(request.document)?;

    let published = publish_revision_as(
        &state.db,
        &article,
        RevisionId::from(request.base_revision_id),
        publisher(&state, &contributor),
        &document,
        &summary,
        request.licence.as_ref(),
        RedactionGeneration::from_request(request.redaction_generation),
    )
    .await?;
    drop(document);
    tracing::info!(
        article_id = %published.article_id.as_uuid(),
        revision_id = %published.revision_id.as_uuid(),
        "article revision published"
    );

    respond_published(&state, published.article_id, published.revision_id).await
}

async fn restore_article_revision(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<(String, String)>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let Path((article, revision)) = path.map_err(|_| ApiError::NotFound)?;
    let article = ArticleLookup::parse(&article).ok_or(ApiError::NotFound)?;
    let revision = Uuid::try_parse(&revision)
        .map(RevisionId::from)
        .map_err(|_| ApiError::NotFound)?;
    check_restore_allowance(&state.db, session.user_id).await?;
    check_publishing_allowance(
        &state.db,
        session.user_id,
        Publication::Revision,
        &state.articles.limits,
    )
    .await?;
    let request: RestoreRevisionRequest =
        read_write_request(request, &state, "base_revision_id and summary").await?;
    let summary = parse_summary(&request.summary)?;
    let base = RevisionId::from(request.base_revision_id);
    check_restore_preconditions(&state.db, &article, revision, base, session.user_id).await?;

    let _document_write = state.articles.begin_document_write()?;
    let published = restore_revision(
        &state.db,
        &article,
        revision,
        base,
        session.user_id,
        &summary,
        &state.articles.limits,
        request.licence.as_ref(),
    )
    .await?;
    tracing::info!(
        article_id = %published.article_id.as_uuid(),
        revision_id = %published.revision_id.as_uuid(),
        restored_revision_id = %revision.as_uuid(),
        "article revision restored"
    );

    respond_published(&state, published.article_id, published.revision_id).await
}

pub(crate) async fn receive_write_body<'a>(
    state: &'a AppState,
    request: Request,
    account: IdentityId,
    expected: &str,
) -> Result<ReceivedBody<'a>, ApiError> {
    state
        .request_bodies
        .receive(request, account, MAX_WRITE_REQUEST_BYTES)
        .await
        .map_err(|error| error.reject(expected))
}

pub(super) async fn read_write_request<T: DeserializeOwned>(
    request: Request,
    state: &AppState,
    expected: &str,
) -> Result<T, ApiError> {
    let Json(body) = Json::<T>::from_request(request, state)
        .await
        .map_err(|rejection| reject_request_body(&rejection, expected))?;
    Ok(body)
}

async fn admit_contributor<'a>(
    state: &'a AppState,
    contributor: &Contributor,
    publication: Publication,
) -> Result<Option<BotWrite<'a>>, ApiError> {
    match contributor {
        Contributor::Account(session) => {
            check_publishing_allowance(
                &state.db,
                session.user_id,
                publication,
                &state.articles.limits,
            )
            .await?;
            Ok(None)
        }
        Contributor::Bot(principal) => {
            let write = state.bots.begin_write(principal.bot)?;
            check_bot_publishing_allowance(&state.db, principal, &state.bots, publication).await?;
            Ok(Some(write))
        }
    }
}

fn publisher<'a>(state: &'a AppState, contributor: &'a Contributor) -> Publisher<'a> {
    match contributor {
        Contributor::Account(session) => Publisher::Account {
            author: session.user_id,
            limits: &state.articles.limits,
        },
        Contributor::Bot(principal) => Publisher::Bot {
            principal,
            settings: &state.bots,
        },
    }
}

fn parse_contributed_summary(
    contributor: &Contributor,
    summary: &str,
) -> Result<RevisionSummary, ApiError> {
    let summary = parse_summary(summary)?;
    if matches!(contributor, Contributor::Bot(_)) && summary.as_str().is_empty() {
        return Err(ApiError::invalid_request(
            "summary_required",
            "bot contributions need a summary",
        ));
    }
    Ok(summary)
}

pub(super) fn parse_summary(summary: &str) -> Result<RevisionSummary, ApiError> {
    RevisionSummary::parse(summary)
        .map_err(|error| ApiError::invalid_request("invalid_summary", error))
}

fn parse_document(document: Value) -> Result<Document, ApiError> {
    Document::from_value(document).map_err(|error| reject_document(&error))
}

pub(crate) async fn respond_published(
    state: &AppState,
    article_id: ArticleId,
    revision_id: RevisionId,
) -> Result<Response, ApiError> {
    let article = find_published_revision(&state.db, article_id, revision_id).await?;
    respond_created(&article)
}

pub(crate) async fn respond_replayed_publication(
    state: &AppState,
    article_id: ArticleId,
    revision_id: RevisionId,
) -> Result<Response, ApiError> {
    let (article, _read) = find_revision(
        &state.db,
        &state.document_reads,
        &ArticleLookup::Id(article_id),
        revision_id,
    )
    .await?;
    respond_created(&article)
}

fn respond_created(article: &ArticleRevision) -> Result<Response, ApiError> {
    let location = match article.revision.parent_id {
        None => format!("/api/v1/articles/{}", article.article_id.as_uuid()),
        Some(_) => format!(
            "/api/v1/articles/{}/revisions/{}",
            article.article_id.as_uuid(),
            article.revision.id.as_uuid()
        ),
    };
    let location = HeaderValue::try_from(location).map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        [(LOCATION, location), (CACHE_CONTROL, NO_STORE)],
        Json(ArticleResponse::from(article)),
    )
        .into_response())
}

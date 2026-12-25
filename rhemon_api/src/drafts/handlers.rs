// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{
        FromRequest, Path, Query, Request, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::{HeaderValue, StatusCode, header::CACHE_CONTROL, header::LOCATION},
    middleware,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use uuid::Uuid;

use super::{
    DraftChanges, DraftFilter, DraftId, DraftKind, DraftTarget, DraftVersion, create_draft,
    delete_draft, find_draft_kind, find_publication_replay, list_drafts, publish_draft,
    publish_profile_draft, read_draft, read_profile_publication_replay, reserve_draft_head,
    responses::{DraftListResponse, DraftResponse, SavedDraftResponse},
    save_draft,
};
use crate::{
    accounts::{
        ContributorSession, CsrfProtectedSession, CurrentSession, IdentityId, ProfileDocument,
        ProfileRevisionId, respond_with_own_document,
    },
    articles::{
        ArticleId, ArticleSlug, Publication, RedactionGeneration, RevisionId, RevisionSummary,
        TextKind, check_publishing_allowance, parse_requested_text_kind, receive_write_body,
        reject_request_body, respond_published, respond_replayed_publication,
    },
    content_language::{ContentLanguage, parse_requested_language},
    error::ApiError,
    licences::{LicenceReference, profile_consent_status},
    state::AppState,
};

const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/drafts",
            get(list_own_drafts).post(create_draft_from_request),
        )
        .route(
            "/api/v1/drafts/{draft}",
            get(get_draft)
                .put(save_draft_from_request)
                .delete(delete_draft_from_request),
        )
        .route(
            "/api/v1/drafts/{draft}/publish",
            post(publish_draft_from_request),
        )
        .layer(middleware::map_response(forbid_storing_responses))
}

async fn forbid_storing_responses(mut response: Response) -> Response {
    response.headers_mut().insert(CACHE_CONTROL, NO_STORE);
    response
}

#[derive(Deserialize)]
struct DraftListQuery {
    kind: Option<String>,
    article: Option<Uuid>,
}

#[derive(Deserialize)]
struct VersionQuery {
    version: Option<String>,
}

#[derive(Deserialize)]
struct CreateDraftRequest {
    kind: String,
    article_id: Option<Uuid>,
    base_revision_id: Option<Uuid>,
    slug: Option<String>,
    language: Option<String>,
    text_kind: Option<String>,
    translation_source_revision_id: Option<Uuid>,
    document: Value,
    redaction_generation: Option<u64>,
}

#[derive(Deserialize)]
struct SaveDraftRequest {
    version: i64,
    document: Value,
    base_revision_id: Option<Uuid>,
    slug: Option<String>,
    language: Option<String>,
    text_kind: Option<String>,
    redaction_generation: Option<u64>,
}

#[derive(Deserialize)]
struct PublishDraftRequest {
    version: i64,
    summary: Option<String>,
    licence: Option<LicenceReference>,
}

fn record_draft_write(state: &AppState, owner: IdentityId) -> Result<(), ApiError> {
    state
        .drafts
        .record_write(owner)
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })
}

fn parse_draft_path(path: Result<Path<String>, PathRejection>) -> Result<DraftId, ApiError> {
    let Path(draft) = path.map_err(|_| ApiError::NotFound)?;
    Uuid::try_parse(&draft)
        .map(DraftId::from)
        .map_err(|_| ApiError::NotFound)
}

fn parse_version(version: i64) -> Result<DraftVersion, ApiError> {
    DraftVersion::new(version).ok_or_else(|| {
        ApiError::invalid_request("invalid_version", "version must be a positive integer")
    })
}

fn parse_slug(slug: &str) -> Result<ArticleSlug, ApiError> {
    ArticleSlug::parse_for_claim(slug)
        .map_err(|error| ApiError::invalid_request("invalid_slug", error))
}

fn parse_kind(kind: &str) -> Result<DraftKind, ApiError> {
    DraftKind::parse(kind).ok_or_else(|| {
        ApiError::invalid_request("invalid_draft_kind", "kind must be article or profile")
    })
}

fn parse_language(language: Option<&str>) -> Result<Option<ContentLanguage>, ApiError> {
    language.map(parse_requested_language).transpose()
}

fn parse_text_kind(text_kind: Option<&str>) -> Result<Option<TextKind>, ApiError> {
    text_kind.map(parse_requested_text_kind).transpose()
}

fn parse_target(request: &CreateDraftRequest) -> Result<DraftTarget, ApiError> {
    match parse_kind(&request.kind)? {
        DraftKind::Article => parse_article_target(request),
        DraftKind::Profile => parse_profile_target(request),
    }
}

fn parse_profile_target(request: &CreateDraftRequest) -> Result<DraftTarget, ApiError> {
    if request.article_id.is_some()
        || request.slug.is_some()
        || request.translation_source_revision_id.is_some()
        || request.text_kind.is_some()
    {
        return Err(ApiError::invalid_request(
            "invalid_draft_target",
            "a draft of a profile has neither article_id, slug, text_kind nor translation_source_revision_id",
        ));
    }
    Ok(DraftTarget::Profile {
        base_revision_id: request.base_revision_id.map(ProfileRevisionId::from),
        language: parse_language(request.language.as_deref())?,
    })
}

fn parse_article_target(request: &CreateDraftRequest) -> Result<DraftTarget, ApiError> {
    if request.article_id.is_some() && request.language.is_some() {
        return Err(ApiError::invalid_request(
            "invalid_draft_target",
            "a draft of an existing article has no language of its own",
        ));
    }
    if request.article_id.is_some() && request.text_kind.is_some() {
        return Err(ApiError::invalid_request(
            "invalid_draft_target",
            "a draft of an existing article has no text kind of its own",
        ));
    }
    if request.article_id.is_some() && request.translation_source_revision_id.is_some() {
        return Err(ApiError::invalid_request(
            "invalid_draft_target",
            "only a draft of a new article can translate another article",
        ));
    }
    match (request.article_id, request.base_revision_id, &request.slug) {
        (None, None, slug) => {
            let slug = slug.as_deref().map(parse_slug).transpose()?;
            let language = parse_language(request.language.as_deref())?
                .unwrap_or(ContentLanguage::UNDETERMINED);
            let text_kind = parse_text_kind(request.text_kind.as_deref())?;
            Ok(match request.translation_source_revision_id {
                Some(source) => DraftTarget::Translation {
                    source_revision_id: RevisionId::from(source),
                    slug,
                    language,
                    text_kind,
                },
                None => DraftTarget::NewArticle {
                    slug,
                    language,
                    text_kind: text_kind.unwrap_or_default(),
                },
            })
        }
        (Some(article_id), Some(base_revision_id), None) => Ok(DraftTarget::Article {
            article_id: ArticleId::from(article_id),
            base_revision_id: RevisionId::from(base_revision_id),
        }),
        _ => Err(ApiError::invalid_request(
            "invalid_draft_target",
            "a draft needs article_id and base_revision_id for an existing article, \
             or neither for a new article, which may have a slug, a language and a text kind",
        )),
    }
}

async fn read_json<T: DeserializeOwned>(
    request: Request,
    state: &AppState,
    expected: &str,
) -> Result<T, ApiError> {
    let Json(body) = Json::<T>::from_request(request, state)
        .await
        .map_err(|rejection| reject_request_body(&rejection, expected))?;
    Ok(body)
}

async fn list_own_drafts(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<DraftListQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let Query(query) = query.map_err(|_| {
        ApiError::invalid_request("invalid_query", "the query parameters are malformed")
    })?;
    let filter = DraftFilter {
        kind: query.kind.as_deref().map(parse_kind).transpose()?,
        article: query.article.map(ArticleId::from),
    };
    let drafts = list_drafts(&state.db, session.user_id, filter)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(DraftListResponse::from(drafts.as_slice())).into_response())
}

async fn get_draft(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    path: Result<Path<String>, PathRejection>,
) -> Result<Response, ApiError> {
    let draft = parse_draft_path(path)?;
    let head = reserve_draft_head(&state.db, &state.document_reads, session.user_id, draft).await?;
    let _document_work = state.drafts.begin_document_work()?;
    let draft = read_draft(&state.db, &head, session.user_id, draft).await?;
    Ok(Json(DraftResponse::from(&draft)).into_response())
}

async fn create_draft_from_request(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    request: Request,
) -> Result<Response, ApiError> {
    record_draft_write(&state, session.user_id)?;
    let expected = "kind, article_id, base_revision_id, slug, language, text_kind, \
                    translation_source_revision_id and document";
    let body = receive_write_body(&state, request, session.user_id, expected).await?;
    let _document_work = state.drafts.begin_document_work()?;
    let request: CreateDraftRequest = body.parse_json(expected)?;
    let target = parse_target(&request)?;

    let saved = create_draft(
        &state.db,
        session.user_id,
        target,
        request.document,
        RedactionGeneration::from_request(request.redaction_generation),
        &state.drafts.limits,
    )
    .await?;
    tracing::info!(draft_id = %saved.metadata.id.as_uuid(), "draft created");

    let location = HeaderValue::try_from(format!("/api/v1/drafts/{}", saved.metadata.id.as_uuid()))
        .map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        [(LOCATION, location)],
        Json(SavedDraftResponse::from(&saved)),
    )
        .into_response())
}

async fn save_draft_from_request(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let draft = parse_draft_path(path)?;
    record_draft_write(&state, session.user_id)?;
    let expected = "version, document, base_revision_id, slug, language and text_kind";
    let body = receive_write_body(&state, request, session.user_id, expected).await?;
    let _document_work = state.drafts.begin_document_work()?;
    let request: SaveDraftRequest = body.parse_json(expected)?;
    let version = parse_version(request.version)?;
    let changes = DraftChanges {
        base_revision_id: request.base_revision_id,
        slug: request.slug.as_deref().map(parse_slug).transpose()?,
        language: parse_language(request.language.as_deref())?,
        text_kind: parse_text_kind(request.text_kind.as_deref())?,
    };

    let saved = save_draft(
        &state.db,
        &state.document_reads,
        session.user_id,
        draft,
        version,
        request.document,
        changes,
        RedactionGeneration::from_request(request.redaction_generation),
        &state.drafts.limits,
    )
    .await?;
    Ok(Json(SavedDraftResponse::from(&saved)).into_response())
}

async fn delete_draft_from_request(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<VersionQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let draft = parse_draft_path(path)?;
    let Query(query) = query.map_err(|_| {
        ApiError::invalid_request("invalid_query", "the query parameters are malformed")
    })?;
    let version = query
        .version
        .and_then(|version| version.parse().ok())
        .and_then(DraftVersion::new)
        .ok_or_else(|| {
            ApiError::invalid_request("invalid_version", "version must be a positive integer")
        })?;

    delete_draft(&state.db, session.user_id, draft, version).await?;
    tracing::info!(draft_id = %draft.as_uuid(), "draft deleted");
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn publish_draft_from_request(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let draft = parse_draft_path(path)?;
    let request: PublishDraftRequest = read_json(request, &state, "version and summary").await?;
    let version = parse_version(request.version)?;
    let kind = find_draft_kind(&state.db, session.user_id, draft)
        .await
        .map_err(ApiError::internal)?
        .ok_or(ApiError::NotFound)?;
    match kind {
        DraftKind::Article => {
            let summary = request.summary.unwrap_or_default();
            publish_article_draft(
                &state,
                session.user_id,
                draft,
                version,
                &summary,
                request.licence.as_ref(),
            )
            .await
        }
        DraftKind::Profile if request.summary.is_some() => Err(ApiError::invalid_request(
            "invalid_summary",
            "a profile document is published without a summary",
        )),
        DraftKind::Profile => {
            publish_own_profile_draft(
                &state,
                session.user_id,
                draft,
                version,
                request.licence.as_ref(),
            )
            .await
        }
    }
}

async fn publish_own_profile_draft(
    state: &AppState,
    owner: IdentityId,
    draft: DraftId,
    version: DraftVersion,
    licence: Option<&LicenceReference>,
) -> Result<Response, ApiError> {
    if let Some((replayed, _read)) =
        read_profile_publication_replay(&state.db, &state.document_reads, owner, draft, version)
            .await?
    {
        return respond_with_profile_consent(state, owner, &replayed).await;
    }
    record_draft_write(state, owner)?;
    let _document_write = state.articles.begin_document_write()?;
    let published = publish_profile_draft(
        &state.db,
        &state.document_reads,
        owner,
        draft,
        version,
        licence,
    )
    .await?;
    tracing::info!(
        draft_id = %draft.as_uuid(),
        revision_id = %published.revision_id.as_uuid(),
        "profile draft published"
    );
    respond_with_profile_consent(state, owner, &published).await
}

async fn respond_with_profile_consent(
    state: &AppState,
    owner: IdentityId,
    document: &ProfileDocument,
) -> Result<Response, ApiError> {
    let licence_consent = profile_consent_status(&state.db, owner.as_uuid())
        .await
        .map_err(ApiError::internal)?;
    Ok(respond_with_own_document(Some(document), &licence_consent))
}

async fn publish_article_draft(
    state: &AppState,
    owner: IdentityId,
    draft: DraftId,
    version: DraftVersion,
    summary: &str,
    licence: Option<&LicenceReference>,
) -> Result<Response, ApiError> {
    let summary = RevisionSummary::parse(summary)
        .map_err(|error| ApiError::invalid_request("invalid_summary", error))?;
    if let Some(replayed) =
        find_publication_replay(&state.db, owner, draft, version, &summary).await?
    {
        return respond_replayed_publication(state, replayed.article_id, replayed.revision_id)
            .await;
    }
    check_publishing_allowance(
        &state.db,
        owner,
        Publication::Revision,
        &state.articles.limits,
    )
    .await?;
    let _document_write = state.articles.begin_document_write()?;

    let publication = publish_draft(
        &state.db,
        &state.document_reads,
        owner,
        draft,
        version,
        &summary,
        &state.articles.limits,
        licence,
    )
    .await?;
    tracing::info!(
        draft_id = %draft.as_uuid(),
        article_id = %publication.article_id.as_uuid(),
        revision_id = %publication.revision_id.as_uuid(),
        replayed = publication.replayed,
        "draft published"
    );
    respond_published(state, publication.article_id, publication.revision_id).await
}

// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::borrow::Cow;

use escarp_api::{
    accounts::IdentityId,
    articles::{
        ArticleLookup, ArticleSlug, PublishedRevision, PublishingLimits, RevisionId,
        RevisionSummary, create_article, find_article, publish_revision,
    },
    config::{ArticleConfig, DraftConfig, MediaConfig},
    drafts::{
        CreateDraftError, DeleteDraftError, DraftChanges, DraftId, DraftLimits, DraftTarget,
        DraftVersion, FindDraftError, PublishDraftError, SaveDraftError, SavedDraft,
        clean_up_publication_receipts, create_draft, delete_draft, find_draft, list_drafts,
        publish_draft, save_draft,
    },
    media::{MediaCleanup, MediaState, MediaStorage, clean_up_media},
};
use escarp_core::document::{Document, DocumentKind, ErrorCode, ValidationLevel};
use serde_json::{Value, json};
use sqlx::PgPool;
use tempfile::TempDir;
use uuid::Uuid;

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";
const WIDGET: &str = "00000000-0000-7000-8000-000000000005";
const FIGURE: &str = "00000000-0000-7000-8000-000000000006";

const CHECK_VIOLATION: &str = "23514";
const FOREIGN_KEY_VIOLATION: &str = "23503";
const INTEGRITY_CONSTRAINT_VIOLATION: &str = "23000";

fn document(title: &str, body: &str) -> Value {
    json!({
        "schema": 1,
        "root": ROOT,
        "nodes": {
            ROOT: { "type": "article", "children": [HEADING, INTRO] },
            HEADING: { "type": "heading", "content": title_content(title) },
            INTRO: {
                "type": "text",
                "blocks": [{
                    "type": "paragraph",
                    "id": PARAGRAPH,
                    "content": [{ "type": "text", "text": body }]
                }]
            }
        }
    })
}

fn title_content(title: &str) -> Value {
    if title.is_empty() {
        json!([])
    } else {
        json!([{ "type": "text", "text": title }])
    }
}

fn with_widget(mut document: Value, question: &str) -> Value {
    document["nodes"][WIDGET] = json!({ "type": "poll", "question": question });
    document["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(WIDGET));
    document
}

fn with_figure(mut document: Value, media: Uuid) -> Value {
    document["nodes"][FIGURE] = json!({ "type": "figure", "media": media, "alt": "An image" });
    document["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(FIGURE));
    document
}

fn canonical(document: Value) -> Value {
    serde_json::to_value(Document::from_value(document).unwrap()).unwrap()
}

fn slug(input: &str) -> ArticleSlug {
    ArticleSlug::parse(input).unwrap()
}

fn summary(input: &str) -> RevisionSummary {
    RevisionSummary::parse(input).unwrap()
}

fn limits() -> DraftLimits {
    DraftLimits::from(&DraftConfig::default())
}

fn publishing_limits() -> PublishingLimits {
    PublishingLimits::from(&ArticleConfig::default())
}

fn version(value: i64) -> DraftVersion {
    DraftVersion::new(value).unwrap()
}

fn new_article(article_slug: Option<&str>) -> DraftTarget {
    DraftTarget::NewArticle {
        slug: article_slug.map(slug),
    }
}

fn existing_article(published: &PublishedRevision) -> DraftTarget {
    DraftTarget::Article {
        article_id: published.article_id,
        base_revision_id: published.revision_id,
    }
}

fn database_error_code(error: &sqlx::Error) -> Option<String> {
    error.as_database_error()?.code().map(Cow::into_owned)
}

async fn insert_author(pool: &PgPool, username: &str) -> IdentityId {
    let id = IdentityId::generate();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', $2)")
        .bind(id)
        .bind(username)
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn publish_article(
    pool: &PgPool,
    author: IdentityId,
    article_slug: &str,
) -> PublishedRevision {
    create_article(
        pool,
        author,
        &slug(article_slug),
        &Document::from_value(document("Escarp", "Published text.")).unwrap(),
        &summary("Create article"),
        &publishing_limits(),
    )
    .await
    .unwrap()
}

async fn draft(pool: &PgPool, owner: IdentityId, target: DraftTarget, body: Value) -> SavedDraft {
    create_draft(pool, owner, target, body, &limits())
        .await
        .unwrap()
}

async fn revision_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM article_revisions")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn draft_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM document_drafts")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn insert_media(pool: &PgPool, owner: IdentityId, status: &str) -> Uuid {
    let id = Uuid::now_v7();
    let mut sha256 = id.as_bytes().to_vec();
    sha256.extend_from_slice(id.as_bytes());
    sqlx::query(
        "INSERT INTO media_blobs (sha256, byte_size, generation)
         VALUES ($1, 100, gen_random_uuid())",
    )
    .bind(&sha256)
    .execute(pool)
    .await
    .unwrap();
    let released = status == "ready" || status == "removed";
    sqlx::query(
        "INSERT INTO media
             (id, owner_id, status, content_type, byte_size, sha256, width, height,
              license, released_at, failure, removed_at, removal_reason)
         VALUES ($1, $2, $3, 'image/png', 100, $4, 10, 10,
                 CASE WHEN $5 THEN 'CC0-1.0' END,
                 CASE WHEN $5 THEN now() END,
                 CASE WHEN $3 = 'failed' THEN 'decoding_failed' END,
                 CASE WHEN $3 = 'removed' THEN now() END,
                 CASE WHEN $3 = 'removed' THEN 'other' END)",
    )
    .bind(id)
    .bind(owner)
    .bind(status)
    .bind(&sha256)
    .bind(released)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn insert_published_media(pool: &PgPool, owner: IdentityId) -> Uuid {
    let media = insert_media(pool, owner, "ready").await;
    create_article(
        pool,
        owner,
        &slug("published"),
        &Document::from_value(with_figure(document("Published", "Text."), media)).unwrap(),
        &summary("Create article"),
        &publishing_limits(),
    )
    .await
    .unwrap();
    media
}

async fn remove_media(pool: &PgPool, media: Uuid) {
    sqlx::query(
        "UPDATE media SET status = 'removed', removed_at = now(), removal_reason = 'other'
         WHERE id = $1",
    )
    .bind(media)
    .execute(pool)
    .await
    .unwrap();
}

async fn draft_references(pool: &PgPool, draft: DraftId) -> Vec<Uuid> {
    sqlx::query_scalar("SELECT media_id FROM document_draft_media WHERE draft_id = $1 ORDER BY 1")
        .bind(draft)
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn stores_incomplete_drafts_with_diagnostics(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;

    let saved = draft(&pool, owner, new_article(None), document("", "Unfinished.")).await;

    assert_eq!(saved.metadata.version, DraftVersion::FIRST);
    assert_eq!(saved.metadata.title, "");
    assert_eq!(saved.metadata.article_id, None);
    assert_eq!(saved.metadata.slug, None);
    assert_eq!(saved.diagnostics.len(), 1);
    assert_eq!(saved.diagnostics[0].code, ErrorCode::InvalidText);
    assert_eq!(
        saved.diagnostics[0].location.map(|id| id.to_string()),
        Some(HEADING.to_owned())
    );
    assert!(!saved.diagnostics_truncated);

    let found = find_draft(&pool, owner, saved.metadata.id).await.unwrap();
    assert_eq!(found.metadata, saved.metadata);
    assert_eq!(found.diagnostics, saved.diagnostics);
    assert_eq!(
        serde_json::to_value(&found.document).unwrap(),
        canonical_draft(document("", "Unfinished."))
    );
}

fn canonical_draft(document: Value) -> Value {
    serde_json::to_value(
        Document::from_value_with(document, DocumentKind::Article, ValidationLevel::Draft)
            .unwrap()
            .document,
    )
    .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_structurally_invalid_drafts(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let mut duplicate = document("Escarp", "Text.");
    duplicate["nodes"][INTRO]["blocks"][0]["id"] = json!(HEADING);
    let mut bad_link = document("Escarp", "Text.");
    bad_link["nodes"][INTRO]["blocks"][0]["content"] = json!([{
        "type": "text",
        "text": "link",
        "marks": [{ "type": "link", "href": "javascript:alert(1)" }]
    }]);
    let mut profile = document("Jane", "Text.");
    let root = profile["root"].as_str().unwrap().to_owned();
    profile["nodes"][&root]["type"] = json!("profile");

    for (body, code) in [
        (json!({ "schema": 1 }), ErrorCode::InvalidDocument),
        (duplicate, ErrorCode::DuplicateId),
        (bad_link, ErrorCode::InvalidLink),
        (profile, ErrorCode::InvalidRoot),
    ] {
        let error = create_draft(&pool, owner, new_article(None), body, &limits())
            .await
            .unwrap_err();
        match error {
            CreateDraftError::InvalidDocument(error) => assert_eq!(error.code(), code),
            error => panic!("unexpected error {error:?}"),
        }
    }
    assert_eq!(draft_count(&pool).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_drafts_private_to_their_owner(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let saved = draft(
        &pool,
        jane,
        new_article(None),
        document("Escarp", "Private."),
    )
    .await;
    let id = saved.metadata.id;

    assert!(matches!(
        find_draft(&pool, john, id).await,
        Err(FindDraftError::NotFound)
    ));
    assert!(matches!(
        save_draft(
            &pool,
            john,
            id,
            DraftVersion::FIRST,
            document("Escarp", "Stolen."),
            DraftChanges::default(),
            &limits()
        )
        .await,
        Err(SaveDraftError::NotFound)
    ));
    assert!(matches!(
        delete_draft(&pool, john, id, DraftVersion::FIRST).await,
        Err(DeleteDraftError::NotFound)
    ));
    assert!(matches!(
        publish_draft(
            &pool,
            john,
            id,
            DraftVersion::FIRST,
            &summary(""),
            &publishing_limits()
        )
        .await,
        Err(PublishDraftError::NotFound)
    ));
    assert!(list_drafts(&pool, john, None).await.unwrap().is_empty());
    assert_eq!(list_drafts(&pool, jane, None).await.unwrap().len(), 1);
    assert_eq!(
        find_draft(&pool, jane, id).await.unwrap().metadata.version,
        DraftVersion::FIRST
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn saves_only_on_the_current_version(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let saved = draft(&pool, owner, new_article(None), document("Escarp", "One.")).await;
    let id = saved.metadata.id;

    let second = save_draft(
        &pool,
        owner,
        id,
        DraftVersion::FIRST,
        document("Escarp", "Two."),
        DraftChanges::default(),
        &limits(),
    )
    .await
    .unwrap();
    assert_eq!(second.metadata.version, version(2));

    let stale = save_draft(
        &pool,
        owner,
        id,
        DraftVersion::FIRST,
        document("Escarp", "Stale tab."),
        DraftChanges::default(),
        &limits(),
    )
    .await;
    assert!(matches!(
        stale,
        Err(SaveDraftError::Conflict { current }) if current == version(2)
    ));
    assert!(matches!(
        delete_draft(&pool, owner, id, DraftVersion::FIRST).await,
        Err(DeleteDraftError::Conflict { current }) if current == version(2)
    ));
    let found = find_draft(&pool, owner, id).await.unwrap();
    assert_eq!(
        serde_json::to_value(&found.document).unwrap(),
        canonical(document("Escarp", "Two."))
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_autosaves_from_one_version_never_overwrite_each_other(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let saved = draft(&pool, owner, new_article(None), document("Escarp", "Base.")).await;
    let id = saved.metadata.id;
    let limits = limits();

    let (first, second) = tokio::join!(
        save_draft(
            &pool,
            owner,
            id,
            DraftVersion::FIRST,
            document("Escarp", "Tab A."),
            DraftChanges::default(),
            &limits,
        ),
        save_draft(
            &pool,
            owner,
            id,
            DraftVersion::FIRST,
            document("Escarp", "Tab B."),
            DraftChanges::default(),
            &limits,
        ),
    );

    let results = [first, second];
    let saved: Vec<_> = results
        .iter()
        .filter_map(|result| result.as_ref().ok())
        .collect();
    assert_eq!(saved.len(), 1);
    assert!(results.iter().any(|result| matches!(
        result,
        Err(SaveDraftError::Conflict { current }) if *current == version(2)
    )));
    let found = find_draft(&pool, owner, id).await.unwrap();
    assert_eq!(found.metadata.version, version(2));
}

#[sqlx::test(migrations = "../migrations")]
async fn allows_one_draft_per_account_and_article(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let article = publish_article(&pool, jane, "escarp").await;
    let limits = limits();

    let (first, second) = tokio::join!(
        create_draft(
            &pool,
            jane,
            existing_article(&article),
            document("Escarp", "A."),
            &limits
        ),
        create_draft(
            &pool,
            jane,
            existing_article(&article),
            document("Escarp", "B."),
            &limits
        ),
    );
    let (created, rejected) = match (first, second) {
        (Ok(created), Err(rejected)) | (Err(rejected), Ok(created)) => (created, rejected),
        results => panic!("expected exactly one draft, got {results:?}"),
    };
    assert!(matches!(
        rejected,
        CreateDraftError::DraftExists(existing) if existing == created.metadata.id
    ));

    draft(
        &pool,
        john,
        existing_article(&article),
        document("Escarp", "C."),
    )
    .await;
    draft(
        &pool,
        jane,
        new_article(None),
        document("Escarp", "New one."),
    )
    .await;
    draft(
        &pool,
        jane,
        new_article(None),
        document("Escarp", "New two."),
    )
    .await;
    assert_eq!(
        list_drafts(&pool, jane, Some(article.article_id))
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(list_drafts(&pool, jane, None).await.unwrap().len(), 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn binds_drafts_to_revisions_of_their_article(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let escarp = publish_article(&pool, owner, "escarp").await;
    let other = publish_article(&pool, owner, "other").await;

    let foreign_base = create_draft(
        &pool,
        owner,
        DraftTarget::Article {
            article_id: escarp.article_id,
            base_revision_id: other.revision_id,
        },
        document("Escarp", "Text."),
        &limits(),
    )
    .await;
    assert!(matches!(
        foreign_base,
        Err(CreateDraftError::UnknownBaseRevision)
    ));

    let saved = draft(
        &pool,
        owner,
        existing_article(&escarp),
        document("Escarp", "Text."),
    )
    .await;
    let save_with = |changes: DraftChanges| {
        let pool = pool.clone();
        async move {
            save_draft(
                &pool,
                owner,
                saved.metadata.id,
                DraftVersion::FIRST,
                document("Escarp", "Text."),
                changes,
                &limits(),
            )
            .await
        }
    };
    assert!(matches!(
        save_with(DraftChanges {
            base_revision_id: Some(other.revision_id),
            slug: None,
        })
        .await,
        Err(SaveDraftError::UnknownBaseRevision)
    ));
    assert!(matches!(
        save_with(DraftChanges {
            base_revision_id: None,
            slug: Some(slug("renamed")),
        })
        .await,
        Err(SaveDraftError::SlugNotApplicable)
    ));

    let new = draft(
        &pool,
        owner,
        new_article(Some("planned")),
        document("Escarp", "New."),
    )
    .await;
    let result = save_draft(
        &pool,
        owner,
        new.metadata.id,
        DraftVersion::FIRST,
        document("Escarp", "New."),
        DraftChanges {
            base_revision_id: Some(escarp.revision_id),
            slug: None,
        },
        &limits(),
    )
    .await;
    assert!(matches!(
        result,
        Err(SaveDraftError::BaseRevisionNotApplicable)
    ));

    let renamed = save_draft(
        &pool,
        owner,
        new.metadata.id,
        DraftVersion::FIRST,
        document("Escarp", "New."),
        DraftChanges {
            base_revision_id: None,
            slug: Some(slug("better-name")),
        },
        &limits(),
    )
    .await
    .unwrap();
    assert_eq!(renamed.metadata.slug.as_deref(), Some("better-name"));
}

#[sqlx::test(migrations = "../migrations")]
async fn enforces_draft_quotas_under_concurrency(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let limits = DraftLimits {
        draft_limit: 2,
        quota_bytes: 100_000,
    };
    create_draft(
        &pool,
        owner,
        new_article(None),
        document("Escarp", "One."),
        &limits,
    )
    .await
    .unwrap();

    let (first, second) = tokio::join!(
        create_draft(
            &pool,
            owner,
            new_article(None),
            document("Escarp", "Two."),
            &limits
        ),
        create_draft(
            &pool,
            owner,
            new_article(None),
            document("Escarp", "Three."),
            &limits
        ),
    );
    let results = [first, second];
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert!(results.iter().any(|result| matches!(
        result,
        Err(CreateDraftError::QuotaExceeded(usage)) if usage.drafts == 2 && usage.draft_limit == 2
    )));
    assert_eq!(draft_count(&pool).await, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_the_stored_bytes_of_an_account(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let small = document("Escarp", "Short.");
    let size = serde_json::to_string(&canonical(small.clone()))
        .unwrap()
        .len() as u64;
    let limits = DraftLimits {
        draft_limit: 10,
        quota_bytes: size * 2 + 50,
    };
    let first = create_draft(&pool, owner, new_article(None), small.clone(), &limits)
        .await
        .unwrap();
    create_draft(&pool, owner, new_article(None), small.clone(), &limits)
        .await
        .unwrap();

    let large = document("Escarp", &"x".repeat(200));
    assert!(matches!(
        create_draft(&pool, owner, new_article(None), large.clone(), &limits).await,
        Err(CreateDraftError::QuotaExceeded(_))
    ));
    assert!(matches!(
        save_draft(
            &pool,
            owner,
            first.metadata.id,
            DraftVersion::FIRST,
            large,
            DraftChanges::default(),
            &limits
        )
        .await,
        Err(SaveDraftError::QuotaExceeded(usage)) if usage.quota_bytes == limits.quota_bytes
    ));

    let tighter = DraftLimits {
        draft_limit: 10,
        quota_bytes: size,
    };
    let shrunk = save_draft(
        &pool,
        owner,
        first.metadata.id,
        DraftVersion::FIRST,
        document("Escarp", "S."),
        DraftChanges::default(),
        &tighter,
    )
    .await;
    assert!(shrunk.is_ok(), "{shrunk:?}");
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_new_articles_from_drafts_with_strict_validation(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let saved = draft(&pool, owner, new_article(None), document("", "Body.")).await;
    let id = saved.metadata.id;

    let publish = |draft_version| {
        let pool = pool.clone();
        async move {
            publish_draft(
                &pool,
                owner,
                id,
                draft_version,
                &summary("Publish"),
                &publishing_limits(),
            )
            .await
        }
    };

    match publish(DraftVersion::FIRST).await {
        Err(PublishDraftError::InvalidDocument(error)) => {
            assert_eq!(error.code(), ErrorCode::InvalidText);
        }
        result => panic!("unexpected result {result:?}"),
    }
    save_draft(
        &pool,
        owner,
        id,
        DraftVersion::FIRST,
        document("Escarp", "Body."),
        DraftChanges::default(),
        &limits(),
    )
    .await
    .unwrap();
    assert!(matches!(
        publish(version(2)).await,
        Err(PublishDraftError::SlugRequired)
    ));
    assert_eq!(revision_count(&pool).await, 0);
    assert_eq!(
        find_draft(&pool, owner, id).await.unwrap().metadata.version,
        version(2)
    );

    save_draft(
        &pool,
        owner,
        id,
        version(2),
        document("Escarp", "Body."),
        DraftChanges {
            base_revision_id: None,
            slug: Some(slug("escarp")),
        },
        &limits(),
    )
    .await
    .unwrap();
    let publication = publish_draft(
        &pool,
        owner,
        id,
        version(3),
        &summary("Publish"),
        &publishing_limits(),
    )
    .await
    .unwrap();

    assert!(!publication.replayed);
    let article = find_article(&pool, &ArticleLookup::Slug(slug("escarp")))
        .await
        .unwrap();
    assert_eq!(article.article_id, publication.article_id);
    assert_eq!(article.revision.id, publication.revision_id);
    assert_eq!(article.revision.author.id, owner);
    assert_eq!(article.revision.summary, "Publish");
    assert_eq!(
        serde_json::to_value(&article.document).unwrap(),
        canonical(document("Escarp", "Body."))
    );
    assert_eq!(draft_count(&pool).await, 0);
    assert!(matches!(
        find_draft(&pool, owner, id).await,
        Err(FindDraftError::Published { article_id, revision_id })
            if article_id == publication.article_id && revision_id == publication.revision_id
    ));
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_drafts_whose_base_revision_is_stale(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let other = insert_author(&pool, "john").await;
    let article = publish_article(&pool, owner, "escarp").await;
    let saved = draft(
        &pool,
        owner,
        existing_article(&article),
        document("Escarp", "Mine."),
    )
    .await;
    let id = saved.metadata.id;
    let head = publish_revision(
        &pool,
        &ArticleLookup::Id(article.article_id),
        article.revision_id,
        other,
        &Document::from_value(document("Escarp", "Theirs.")).unwrap(),
        &summary("Concurrent edit"),
        &publishing_limits(),
    )
    .await
    .unwrap();

    let stale = publish_draft(
        &pool,
        owner,
        id,
        DraftVersion::FIRST,
        &summary("Mine"),
        &publishing_limits(),
    )
    .await;
    assert!(matches!(
        stale,
        Err(PublishDraftError::Publish(escarp_api::articles::PublishRevisionError::Conflict { head: current }))
            if current == head.revision_id
    ));
    assert_eq!(
        find_draft(&pool, owner, id).await.unwrap().metadata.version,
        DraftVersion::FIRST
    );

    let rebased = save_draft(
        &pool,
        owner,
        id,
        DraftVersion::FIRST,
        document("Escarp", "Mine, merged with theirs."),
        DraftChanges {
            base_revision_id: Some(head.revision_id),
            slug: None,
        },
        &limits(),
    )
    .await
    .unwrap();
    assert_eq!(rebased.metadata.base_revision_id, Some(head.revision_id));
    let publication = publish_draft(
        &pool,
        owner,
        id,
        rebased.metadata.version,
        &summary("Mine"),
        &publishing_limits(),
    )
    .await
    .unwrap();
    let current = find_article(&pool, &ArticleLookup::Id(article.article_id))
        .await
        .unwrap();
    assert_eq!(current.revision.id, publication.revision_id);
    assert_eq!(current.revision.parent_id, Some(head.revision_id));
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_identical_publications_only(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let other = insert_author(&pool, "john").await;
    let saved = draft(
        &pool,
        owner,
        new_article(Some("escarp")),
        document("Escarp", "Body."),
    )
    .await;
    let id = saved.metadata.id;
    let publish = |account, draft_version, text: &'static str| {
        let pool = pool.clone();
        async move {
            publish_draft(
                &pool,
                account,
                id,
                draft_version,
                &summary(text),
                &publishing_limits(),
            )
            .await
        }
    };

    let original = publish(owner, DraftVersion::FIRST, "Publish")
        .await
        .unwrap();
    let revisions = revision_count(&pool).await;

    let replayed = publish(owner, DraftVersion::FIRST, "  Publish  ")
        .await
        .unwrap();
    assert!(replayed.replayed);
    assert_eq!(replayed.article_id, original.article_id);
    assert_eq!(replayed.revision_id, original.revision_id);

    for result in [
        publish(owner, DraftVersion::FIRST, "Something else").await,
        publish(owner, version(2), "Publish").await,
    ] {
        assert!(matches!(
            result,
            Err(PublishDraftError::AlreadyPublished { article_id, revision_id })
                if article_id == original.article_id && revision_id == original.revision_id
        ));
    }
    assert!(matches!(
        publish(other, DraftVersion::FIRST, "Publish").await,
        Err(PublishDraftError::NotFound)
    ));
    assert_eq!(revision_count(&pool).await, revisions);
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_identical_publications_create_one_revision(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let saved = draft(
        &pool,
        owner,
        new_article(Some("escarp")),
        document("Escarp", "Body."),
    )
    .await;
    let id = saved.metadata.id;
    let limits = publishing_limits();
    let text = summary("Publish");

    let (first, second) = tokio::join!(
        publish_draft(&pool, owner, id, DraftVersion::FIRST, &text, &limits),
        publish_draft(&pool, owner, id, DraftVersion::FIRST, &text, &limits),
    );
    let first = first.unwrap();
    let second = second.unwrap();

    assert_eq!(first.revision_id, second.revision_id);
    assert!(first.replayed != second.replayed);
    assert_eq!(revision_count(&pool).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn serializes_saving_deleting_and_publishing_one_draft(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let saved = draft(
        &pool,
        owner,
        new_article(Some("escarp")),
        document("Escarp", "Body."),
    )
    .await;
    let id = saved.metadata.id;
    let draft_limits = limits();
    let article_limits = publishing_limits();
    let text = summary("Publish");

    let (saving, deleting, publishing) = tokio::join!(
        save_draft(
            &pool,
            owner,
            id,
            DraftVersion::FIRST,
            document("Escarp", "Edited."),
            DraftChanges::default(),
            &draft_limits,
        ),
        delete_draft(&pool, owner, id, DraftVersion::FIRST),
        publish_draft(
            &pool,
            owner,
            id,
            DraftVersion::FIRST,
            &text,
            &article_limits
        ),
    );

    let successes = usize::from(saving.is_ok())
        + usize::from(deleting.is_ok())
        + usize::from(publishing.is_ok());
    assert_eq!(successes, 1, "{saving:?} {deleting:?} {publishing:?}");
    assert!(!matches!(saving, Err(SaveDraftError::Database(_))));
    assert!(!matches!(deleting, Err(DeleteDraftError::Database(_))));
    assert!(!matches!(publishing, Err(PublishDraftError::Database(_))));
    let remaining = draft_count(&pool).await;
    let revisions = revision_count(&pool).await;
    if saving.is_ok() {
        assert_eq!((remaining, revisions), (1, 0));
    } else if deleting.is_ok() {
        assert_eq!((remaining, revisions), (0, 0));
    } else {
        assert_eq!((remaining, revisions), (0, 1));
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn rolls_back_failed_publications(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let media = insert_media(&pool, owner, "uploading").await;
    let body = with_figure(document("Escarp", "Body."), media);
    let saved = draft(&pool, owner, new_article(Some("escarp")), body).await;
    let id = saved.metadata.id;
    let revisions = revision_count(&pool).await;

    for _ in 0..2 {
        let result = publish_draft(
            &pool,
            owner,
            id,
            DraftVersion::FIRST,
            &summary("Publish"),
            &publishing_limits(),
        )
        .await;
        assert!(
            matches!(result, Err(PublishDraftError::Create(_))),
            "{result:?}"
        );
    }

    assert_eq!(revision_count(&pool).await, revisions);
    assert_eq!(draft_references(&pool, id).await, vec![media]);
    let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM article_draft_publications")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(receipts, 0);
    assert_eq!(
        find_draft(&pool, owner, id).await.unwrap().metadata.version,
        DraftVersion::FIRST
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn preserves_unknown_content_without_weakening_publication(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let with_poll = with_widget(document("Escarp", "Body."), "Useful?");
    let saved = draft(&pool, owner, new_article(Some("escarp")), with_poll.clone()).await;
    let found = find_draft(&pool, owner, saved.metadata.id).await.unwrap();
    assert_eq!(
        serde_json::to_value(&found.document).unwrap()["nodes"][WIDGET],
        json!({ "type": "poll", "question": "Useful?" })
    );

    let result = publish_draft(
        &pool,
        owner,
        saved.metadata.id,
        DraftVersion::FIRST,
        &summary("Publish"),
        &publishing_limits(),
    )
    .await;
    assert!(matches!(
        result,
        Err(PublishDraftError::Create(escarp_api::articles::CreateArticleError::InvalidDocument(error)))
            if error.code() == ErrorCode::UnknownContent
    ));

    let article = publish_article(&pool, owner, "existing").await;
    let base = insert_head_with_document(&pool, &article, owner, with_poll.clone()).await;
    let changed = with_widget(document("Escarp", "Edited."), "Changed?");
    let kept = with_widget(document("Escarp", "Edited."), "Useful?");
    let target = DraftTarget::Article {
        article_id: article.article_id,
        base_revision_id: base,
    };
    let existing = draft(&pool, owner, target, changed.clone()).await;
    let result = publish_draft(
        &pool,
        owner,
        existing.metadata.id,
        DraftVersion::FIRST,
        &summary("Edit"),
        &publishing_limits(),
    )
    .await;
    assert!(matches!(
        result,
        Err(PublishDraftError::Publish(escarp_api::articles::PublishRevisionError::InvalidDocument(error)))
            if error.code() == ErrorCode::UnknownContent
    ));

    save_draft(
        &pool,
        owner,
        existing.metadata.id,
        DraftVersion::FIRST,
        kept,
        DraftChanges::default(),
        &limits(),
    )
    .await
    .unwrap();
    publish_draft(
        &pool,
        owner,
        existing.metadata.id,
        version(2),
        &summary("Edit"),
        &publishing_limits(),
    )
    .await
    .unwrap();
}

async fn insert_head_with_document(
    pool: &PgPool,
    article: &PublishedRevision,
    author: IdentityId,
    document: Value,
) -> RevisionId {
    let revision = RevisionId::generate();
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO article_revisions
             (id, article_id, parent_revision_id, author_identity_id, summary, schema_version,
              document)
         VALUES ($1, $2, $3, $4, 'Widget', 1, $5)",
    )
    .bind(revision)
    .bind(article.article_id)
    .bind(article.revision_id)
    .bind(author)
    .bind(&document)
    .execute(&mut *transaction)
    .await
    .unwrap();
    sqlx::query("UPDATE articles SET head_revision_id = $2 WHERE id = $1")
        .bind(article.article_id)
        .bind(revision)
        .execute(&mut *transaction)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    revision
}

#[sqlx::test(migrations = "../migrations")]
async fn references_only_media_the_owner_may_use(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let own_upload = insert_media(&pool, jane, "uploading").await;
    let own_ready = insert_media(&pool, jane, "ready").await;
    let public = insert_published_media(&pool, john).await;
    let foreign_private = insert_media(&pool, john, "ready").await;
    let foreign_upload = insert_media(&pool, john, "uploading").await;
    let own_removed = insert_media(&pool, jane, "removed").await;
    let own_failed = insert_media(&pool, jane, "failed").await;

    for media in [own_upload, own_ready, public] {
        let saved = draft(
            &pool,
            jane,
            new_article(None),
            with_figure(document("Escarp", "Body."), media),
        )
        .await;
        assert_eq!(
            draft_references(&pool, saved.metadata.id).await,
            vec![media]
        );
    }
    for media in [
        foreign_private,
        foreign_upload,
        own_removed,
        own_failed,
        Uuid::now_v7(),
    ] {
        let result = create_draft(
            &pool,
            jane,
            new_article(None),
            with_figure(document("Escarp", "Body."), media),
            &limits(),
        )
        .await;
        assert!(
            matches!(result, Err(CreateDraftError::UnavailableMedia(id)) if id.as_uuid() == media),
            "{media}"
        );
    }
    assert_eq!(draft_count(&pool).await, 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_references_to_media_removed_later(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let public = insert_published_media(&pool, john).await;
    let replacement = insert_media(&pool, jane, "uploading").await;
    let body = with_figure(document("Escarp", "Body."), public);
    let saved = draft(&pool, jane, new_article(Some("escarp")), body.clone()).await;
    let id = saved.metadata.id;
    remove_media(&pool, public).await;

    let kept = save_draft(
        &pool,
        jane,
        id,
        DraftVersion::FIRST,
        with_figure(document("Escarp", "Edited."), public),
        DraftChanges::default(),
        &limits(),
    )
    .await;
    assert!(kept.is_ok(), "{kept:?}");
    assert_eq!(draft_references(&pool, id).await, vec![public]);

    let publication = publish_draft(
        &pool,
        jane,
        id,
        version(2),
        &summary("Publish"),
        &publishing_limits(),
    )
    .await;
    assert!(matches!(
        publication,
        Err(PublishDraftError::Create(escarp_api::articles::CreateArticleError::UnavailableMedia(media)))
            if media.as_uuid() == public
    ));

    save_draft(
        &pool,
        jane,
        id,
        version(2),
        with_figure(document("Escarp", "Edited."), replacement),
        DraftChanges::default(),
        &limits(),
    )
    .await
    .unwrap();
    assert_eq!(draft_references(&pool, id).await, vec![replacement]);
    let readded = save_draft(
        &pool,
        jane,
        id,
        version(3),
        with_figure(document("Escarp", "Edited."), public),
        DraftChanges::default(),
        &limits(),
    )
    .await;
    assert!(matches!(
        readded,
        Err(SaveDraftError::UnavailableMedia(media)) if media.as_uuid() == public
    ));
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_released_media_when_publishing_drafts(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let media = insert_media(&pool, owner, "ready").await;
    sqlx::query("UPDATE media SET released_at = NULL WHERE id = $1")
        .bind(media)
        .execute(&pool)
        .await
        .unwrap();
    let saved = draft(
        &pool,
        owner,
        new_article(Some("escarp")),
        with_figure(document("Escarp", "Body."), media),
    )
    .await;

    let result = publish_draft(
        &pool,
        owner,
        saved.metadata.id,
        DraftVersion::FIRST,
        &summary("Publish"),
        &publishing_limits(),
    )
    .await;

    assert!(matches!(
        result,
        Err(PublishDraftError::Create(escarp_api::articles::CreateArticleError::MediaNotReleased(id)))
            if id.as_uuid() == media
    ));
    assert_eq!(draft_count(&pool).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn database_keeps_draft_bindings_consistent(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let escarp = publish_article(&pool, jane, "escarp").await;
    let other = publish_article(&pool, jane, "other").await;
    let saved = draft(
        &pool,
        jane,
        existing_article(&escarp),
        document("Escarp", "Text."),
    )
    .await;
    let id = saved.metadata.id;

    let rebind = sqlx::query(
        "UPDATE article_drafts SET article_id = $2, base_revision_id = $3 WHERE draft_id = $1",
    )
    .bind(id)
    .bind(other.article_id)
    .bind(other.revision_id)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        database_error_code(&rebind).as_deref(),
        Some(INTEGRITY_CONSTRAINT_VIOLATION)
    );

    let foreign_base =
        sqlx::query("UPDATE article_drafts SET base_revision_id = $2 WHERE draft_id = $1")
            .bind(id)
            .bind(other.revision_id)
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(
        database_error_code(&foreign_base).as_deref(),
        Some(FOREIGN_KEY_VIOLATION)
    );

    let new_owner = sqlx::query("UPDATE document_drafts SET owner_id = $2 WHERE id = $1")
        .bind(id)
        .bind(john)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        database_error_code(&new_owner).as_deref(),
        Some(FOREIGN_KEY_VIOLATION)
    );

    let orphan = DraftId::generate();
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO document_drafts (id, owner_id, kind, schema_version, document, document_bytes)
         VALUES ($1, $2, 'article', 1, '{}', 2)",
    )
    .bind(orphan)
    .bind(jane)
    .execute(&mut *transaction)
    .await
    .unwrap();
    let mismatched_owner = sqlx::query(
        "INSERT INTO article_drafts (draft_id, kind, owner_id) VALUES ($1, 'article', $2)",
    )
    .bind(orphan)
    .bind(john)
    .execute(&mut *transaction)
    .await
    .unwrap_err();
    assert_eq!(
        database_error_code(&mismatched_owner).as_deref(),
        Some(FOREIGN_KEY_VIOLATION)
    );
    transaction.rollback().await.unwrap();

    let mut transaction = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO document_drafts (id, owner_id, kind, schema_version, document, document_bytes)
         VALUES ($1, $2, 'article', 1, '{}', 2)",
    )
    .bind(orphan)
    .bind(jane)
    .execute(&mut *transaction)
    .await
    .unwrap();
    let unbound = transaction.commit().await.unwrap_err();
    assert_eq!(
        database_error_code(&unbound).as_deref(),
        Some(INTEGRITY_CONSTRAINT_VIOLATION)
    );

    let mut transaction = pool.begin().await.unwrap();
    sqlx::query("DELETE FROM article_drafts WHERE draft_id = $1")
        .bind(id)
        .execute(&mut *transaction)
        .await
        .unwrap();
    let unbinding = transaction.commit().await.unwrap_err();
    assert_eq!(
        database_error_code(&unbinding).as_deref(),
        Some(INTEGRITY_CONSTRAINT_VIOLATION)
    );

    for (article, base, proposed_slug) in [
        (Some(escarp.article_id), None, None),
        (None, Some(escarp.revision_id), None),
        (
            Some(escarp.article_id),
            Some(escarp.revision_id),
            Some("slug"),
        ),
        (None, None, Some("random")),
        (None, None, Some("Not A Slug")),
    ] {
        let candidate = DraftId::generate();
        let mut transaction = pool.begin().await.unwrap();
        sqlx::query(
            "INSERT INTO document_drafts
                 (id, owner_id, kind, schema_version, document, document_bytes)
             VALUES ($1, $2, 'article', 1, '{}', 2)",
        )
        .bind(candidate)
        .bind(jane)
        .execute(&mut *transaction)
        .await
        .unwrap();
        let error = sqlx::query(
            "INSERT INTO article_drafts
                 (draft_id, kind, owner_id, article_id, base_revision_id, proposed_slug)
             VALUES ($1, 'article', $2, $3, $4, $5)",
        )
        .bind(candidate)
        .bind(jane)
        .bind(article)
        .bind(base)
        .bind(proposed_slug)
        .execute(&mut *transaction)
        .await
        .unwrap_err();
        assert_eq!(
            database_error_code(&error).as_deref(),
            Some(CHECK_VIOLATION),
            "{article:?} {base:?} {proposed_slug:?}"
        );
        transaction.rollback().await.unwrap();
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_publication_receipts_after_their_retention(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    for text in ["Old", "Recent"] {
        let saved = draft(
            &pool,
            owner,
            new_article(Some(&text.to_lowercase())),
            document(text, "Body."),
        )
        .await;
        publish_draft(
            &pool,
            owner,
            saved.metadata.id,
            DraftVersion::FIRST,
            &summary(text),
            &publishing_limits(),
        )
        .await
        .unwrap();
    }
    sqlx::query(
        "UPDATE article_draft_publications SET published_at = now() - interval '8 days'
         WHERE revision_id IN (SELECT id FROM article_revisions WHERE summary = 'Old')",
    )
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(clean_up_publication_receipts(&pool).await.unwrap(), 1);
    let remaining: Vec<String> = sqlx::query_scalar(
        "SELECT article_revisions.summary FROM article_draft_publications
         JOIN article_revisions ON article_revisions.id = article_draft_publications.revision_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(remaining, vec!["Recent".to_owned()]);
    assert!(
        find_article(&pool, &ArticleLookup::Slug(slug("old")))
            .await
            .is_ok()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn media_cleanup_keeps_media_referenced_by_drafts(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let stale_upload = insert_media(&pool, owner, "uploading").await;
    let failing = insert_media(&pool, owner, "uploading").await;
    let mut body = with_figure(document("Escarp", "Body."), stale_upload);
    body["nodes"][WIDGET] = json!({ "type": "figure", "media": failing, "alt": "Second" });
    body["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(WIDGET));
    let saved = draft(&pool, owner, new_article(None), body).await;
    sqlx::query("UPDATE media SET created_at = now() - interval '1 day' WHERE id = $1")
        .bind(stale_upload)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE media SET status = 'failed', failure = 'decoding_failed',
             updated_at = now() - interval '30 days'
         WHERE id = $1",
    )
    .bind(failing)
    .execute(&pool)
    .await
    .unwrap();
    let directory = TempDir::new().unwrap();
    let media = MediaState::new(
        MediaStorage::local(directory.path()).unwrap(),
        &MediaConfig::default(),
    );

    let kept = clean_up_media(&pool, &media).await.unwrap();
    assert_eq!(kept, MediaCleanup::default());
    assert_eq!(draft_references(&pool, saved.metadata.id).await.len(), 2);

    delete_draft(&pool, owner, saved.metadata.id, DraftVersion::FIRST)
        .await
        .unwrap();
    let removed = clean_up_media(&pool, &media).await.unwrap();
    assert_eq!(removed.abandoned_uploads, 1);
    assert_eq!(removed.failed_media, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn media_cleanup_and_new_draft_references_never_conflict(pool: PgPool) {
    let owner = insert_author(&pool, "jane").await;
    let mut uploads = Vec::new();
    for _ in 0..40 {
        let media = insert_media(&pool, owner, "uploading").await;
        sqlx::query("UPDATE media SET created_at = now() - interval '1 day' WHERE id = $1")
            .bind(media)
            .execute(&pool)
            .await
            .unwrap();
        uploads.push(media);
    }
    let directory = TempDir::new().unwrap();
    let media_state = MediaState::new(
        MediaStorage::local(directory.path()).unwrap(),
        &MediaConfig::default(),
    );
    let referencing = async {
        let mut results = Vec::new();
        for media in &uploads {
            let body = with_figure(document("Escarp", "Body."), *media);
            results.push((
                *media,
                create_draft(&pool, owner, new_article(None), body, &limits()).await,
            ));
        }
        results
    };
    let cleaning = async {
        let mut runs = Vec::new();
        for _ in 0..20 {
            runs.push(clean_up_media(&pool, &media_state).await);
            tokio::task::yield_now().await;
        }
        runs
    };

    let (results, runs) = tokio::join!(referencing, cleaning);

    for run in runs {
        assert!(run.is_ok(), "{run:?}");
    }
    for (media, result) in results {
        match result {
            Ok(saved) => assert_eq!(
                draft_references(&pool, saved.metadata.id).await,
                vec![media]
            ),
            Err(CreateDraftError::UnavailableMedia(id)) => assert_eq!(id.as_uuid(), media),
            Err(error) => panic!("unexpected error {error:?}"),
        }
    }
    let dangling: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM document_draft_media
         WHERE NOT EXISTS (SELECT 1 FROM media WHERE media.id = document_draft_media.media_id)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(dangling, 0);
}

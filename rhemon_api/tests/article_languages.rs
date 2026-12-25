// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[path = "common/migrations.rs"]
mod migrations;
#[path = "common/undetermined_articles.rs"]
mod undetermined_articles;

use std::{borrow::Cow, collections::BTreeSet, time::Duration};

use axum::{
    Router,
    body::Body,
    http::{
        HeaderMap, Request, StatusCode,
        header::{CACHE_CONTROL, ETAG, IF_NONE_MATCH},
    },
};
use http_body_util::BodyExt;
use migrations::{apply_all_migrations, apply_migrations_before};
use rhemon_api::articles::RedactionGeneration;
use rhemon_api::licences::LicenceReference;
use rhemon_api::{
    accounts::IdentityId,
    app::build_router,
    articles::{
        ArticleId, ArticleLookup, ArticleRevision, ArticleSlug, ArticleTitle,
        ChangeArticleAddressError, PageSize, PublishedRevision, PublishingLimits, RevisionId,
        RevisionSummary, TextKind, change_article_language, create_article, find_article,
        find_random_article, list_articles, publish_revision,
    },
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, DraftConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig,
    },
    content_language::{ContentLanguage, ContentLanguageFilter},
    drafts::{
        DraftChanges, DraftId, DraftLimits, DraftTarget, DraftVersion, create_draft, find_draft,
        publish_draft, save_draft,
    },
    state::AppState,
};
use rhemon_core::document::Document;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use undetermined_articles::insert_undetermined_article;
use uuid::Uuid;

const ARTICLE_LANGUAGES_MIGRATION: i64 = 20_261_220_110_000;
const CHECK_VIOLATION: &str = "23514";
const RESTRICT_VIOLATION: &str = "23001";

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";

fn draft_reads() -> &'static rhemon_api::document_reads::DocumentReads {
    static READS: std::sync::LazyLock<rhemon_api::document_reads::DocumentReads> =
        std::sync::LazyLock::new(rhemon_api::document_reads::DocumentReads::default);
    &READS
}

async fn read_article(
    pool: &PgPool,
    lookup: &ArticleLookup,
) -> Result<rhemon_api::articles::ArticleRevision, rhemon_api::articles::FindArticleError> {
    find_article(
        pool,
        &rhemon_api::document_reads::DocumentReads::default(),
        lookup,
    )
    .await
    .map(|(article, _)| article)
}

fn document_value(body: &str) -> Value {
    json!({
        "schema": 1,
        "root": ROOT,
        "nodes": {
            ROOT: { "type": "article", "children": [HEADING, INTRO] },
            HEADING: { "type": "heading", "content": [{ "type": "text", "text": "Rhemon" }] },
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

fn document(body: &str) -> Document {
    Document::from_value(document_value(body)).unwrap()
}

fn canonical(body: &str) -> Value {
    serde_json::to_value(document(body)).unwrap()
}

fn slug(input: &str) -> ArticleSlug {
    ArticleSlug::parse(input).unwrap()
}

fn summary() -> RevisionSummary {
    RevisionSummary::parse("").unwrap()
}

fn language(input: &str) -> ContentLanguage {
    ContentLanguage::parse(input).unwrap()
}

fn filter(input: &str) -> ContentLanguageFilter {
    ContentLanguageFilter::parse(input).unwrap()
}

fn publishing_limits() -> PublishingLimits {
    PublishingLimits::from(&ArticleConfig::default())
}

fn draft_limits() -> DraftLimits {
    DraftLimits::from(&DraftConfig::default())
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

async fn create(
    pool: &PgPool,
    author: IdentityId,
    article_slug: &str,
    tag: &str,
) -> PublishedRevision {
    if tag == "und" {
        let article_id = ArticleId::generate();
        let revision_id = insert_undetermined_article(
            pool,
            article_id.as_uuid(),
            author,
            article_slug,
            "Rhemon",
            &canonical("First."),
        )
        .await;
        return PublishedRevision {
            article_id,
            revision_id: RevisionId::from(revision_id),
            parent_id: None,
            title: ArticleTitle::from_document(&document("First.")).unwrap(),
        };
    }
    create_article(
        pool,
        author,
        &slug(article_slug),
        language(tag),
        TextKind::Article,
        &document("First."),
        &summary(),
        &publishing_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .unwrap()
}

async fn publish(
    pool: &PgPool,
    base: &PublishedRevision,
    author: IdentityId,
    body: &str,
) -> PublishedRevision {
    publish_revision(
        pool,
        &ArticleLookup::Id(base.article_id),
        base.revision_id,
        author,
        &document(body),
        &summary(),
        &publishing_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .unwrap()
}

async fn change(
    pool: &PgPool,
    article: ArticleId,
    expected: &str,
    tag: &str,
    actor: IdentityId,
) -> Result<(), ChangeArticleAddressError> {
    change_article_language(
        pool,
        &ArticleLookup::Id(article),
        language(expected),
        language(tag),
        None,
        actor,
    )
    .await
}

async fn read(pool: &PgPool, article: ArticleId) -> ArticleRevision {
    read_article(pool, &ArticleLookup::Id(article))
        .await
        .unwrap()
}

async fn history(pool: &PgPool, article: ArticleId) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT previous_language, language
         FROM article_language_changes
         WHERE article_id = $1
         ORDER BY id",
    )
    .bind(article)
    .fetch_all(pool)
    .await
    .unwrap()
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(previous, next)| ((*previous).to_owned(), (*next).to_owned()))
        .collect()
}

#[sqlx::test(migrations = "../migrations")]
async fn records_every_language_change_without_a_revision(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let article = create(&pool, jane, "rhemon", "und").await;
    sqlx::query("UPDATE articles SET updated_at = '2000-01-01 00:00:00+00'")
        .execute(&pool)
        .await
        .unwrap();

    change(&pool, article.article_id, "und", "de", jane)
        .await
        .unwrap();
    change(&pool, article.article_id, "de", "de-AT", jane)
        .await
        .unwrap();
    for expected in ["de-AT", "und", "en"] {
        change(&pool, article.article_id, expected, "de-AT", jane)
            .await
            .unwrap();
    }

    let current = read(&pool, article.article_id).await;
    assert_eq!(current.language, language("de-AT"));
    assert_eq!(current.revision.id, article.revision_id);
    assert_eq!(
        history(&pool, article.article_id).await,
        pairs(&[("und", "de"), ("de", "de-AT")])
    );
    let (revisions, untouched): (i64, bool) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM article_revisions),
                (SELECT updated_at = '2000-01-01 00:00:00+00' FROM articles)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(revisions, 1);
    assert!(untouched);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_outdated_and_undetermined_language_changes(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let article = create(&pool, jane, "rhemon", "de").await.article_id;

    let outdated = change(&pool, article, "und", "en", jane).await;
    assert!(matches!(
        outdated,
        Err(ChangeArticleAddressError::LanguageConflict { current }) if current == language("de")
    ));
    for expected in ["de", "und"] {
        assert!(matches!(
            change(&pool, article, expected, "und", jane).await,
            Err(ChangeArticleAddressError::Undetermined)
        ));
    }
    assert!(matches!(
        change(&pool, ArticleId::generate(), "und", "de", jane).await,
        Err(ChangeArticleAddressError::NotFound)
    ));

    assert_eq!(read(&pool, article).await.language, language("de"));
    assert!(history(&pool, article).await.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn lets_only_one_of_two_concurrent_language_changes_win(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let article = create(&pool, jane, "rhemon", "und").await.article_id;
    let mut expected = Vec::new();
    let mut current = "und";

    for (first, second) in [("de", "en"), ("fr", "es"), ("it", "nl"), ("pl", "cs")] {
        let (one, two) = tokio::join!(
            change(&pool, article, current, first, jane),
            change(&pool, article, current, second, jane),
        );
        let (winner, reported) = match (one, two) {
            (Ok(()), Err(ChangeArticleAddressError::LanguageConflict { current })) => {
                (first, current)
            }
            (Err(ChangeArticleAddressError::LanguageConflict { current }), Ok(())) => {
                (second, current)
            }
            other => panic!("exactly one change must succeed: {other:?}"),
        };
        assert_eq!(reported, language(winner));
        expected.push((current, winner));
        current = winner;
    }

    assert_eq!(read(&pool, article).await.language, language(current));
    assert_eq!(history(&pool, article).await, pairs(&expected));
}

async fn wait_for_blocked_queries(pool: &PgPool, count: i64) {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let blocked: i64 = sqlx::query_scalar(
                "SELECT count(*)
                 FROM pg_stat_activity
                 WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(pool)
            .await
            .unwrap();
            if blocked >= count {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_publications_and_language_changes_keep_both_results(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let article = create(&pool, jane, "rhemon", "und").await;
    let article_id = article.article_id;

    let mut blocker = pool.begin().await.unwrap();
    sqlx::query("SELECT FROM articles FOR UPDATE")
        .execute(&mut *blocker)
        .await
        .unwrap();
    let publication = tokio::spawn({
        let pool = pool.clone();
        async move { publish(&pool, &article, jane, "Second.").await }
    });
    let correction = tokio::spawn({
        let pool = pool.clone();
        async move { change(&pool, article_id, "und", "de", jane).await }
    });
    wait_for_blocked_queries(&pool, 2).await;
    blocker.rollback().await.unwrap();

    let mut head = publication.await.unwrap();
    correction.await.unwrap().unwrap();
    let current = read(&pool, article_id).await;
    assert_eq!(current.revision.id, head.revision_id);
    assert_eq!(current.language, language("de"));

    for (expected, tag) in [("de", "en"), ("en", "fr"), ("fr", "de-AT")] {
        let (published, changed) = tokio::join!(
            publish(&pool, &head, jane, tag),
            change(&pool, article_id, expected, tag, jane),
        );
        changed.unwrap();
        let current = read(&pool, article_id).await;
        assert_eq!(current.revision.id, published.revision_id);
        assert_eq!(current.language, language(tag));
        head = published;
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn publishing_an_outdated_draft_keeps_a_corrected_language(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let article = create(&pool, jane, "rhemon", "und").await;
    let draft = create_draft(
        &pool,
        jane,
        DraftTarget::Article {
            article_id: article.article_id,
            base_revision_id: article.revision_id,
        },
        document_value("Edited."),
        RedactionGeneration::default(),
        &draft_limits(),
    )
    .await
    .unwrap();
    assert_eq!(draft.metadata.language, ContentLanguage::UNDETERMINED);

    change(&pool, article.article_id, "und", "de", jane)
        .await
        .unwrap();
    let stored = find_draft(&pool, draft_reads(), jane, draft.metadata.id)
        .await
        .unwrap();
    assert_eq!(stored.metadata.language, language("de"));
    publish_draft(
        &pool,
        draft_reads(),
        jane,
        draft.metadata.id,
        draft.metadata.version,
        &summary(),
        &publishing_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .unwrap();

    let current = read(&pool, article.article_id).await;
    assert_ne!(current.revision.id, article.revision_id);
    assert_eq!(current.language, language("de"));
}

#[sqlx::test(migrations = "../migrations")]
async fn never_changes_or_removes_the_language_history(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let article = create(&pool, jane, "rhemon", "und").await.article_id;
    change(&pool, article, "und", "de", jane).await.unwrap();

    for statement in [
        "UPDATE article_language_changes SET language = 'en'",
        "DELETE FROM article_language_changes",
        "TRUNCATE article_language_changes",
    ] {
        let error = sqlx::raw_sql(statement).execute(&pool).await.unwrap_err();
        assert_eq!(
            database_error_code(&error).as_deref(),
            Some(RESTRICT_VIOLATION),
            "{statement}"
        );
    }
    for next in ["und", "de", "German"] {
        let error = sqlx::query(
            "INSERT INTO article_language_changes
                 (id, article_id, previous_language, language, actor_id)
             VALUES ($1, $2, 'de', $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(article)
        .bind(next)
        .bind(jane)
        .execute(&pool)
        .await
        .unwrap_err();
        assert_eq!(
            database_error_code(&error).as_deref(),
            Some(CHECK_VIOLATION),
            "{next}"
        );
    }
    assert_eq!(history(&pool, article).await, pairs(&[("und", "de")]));
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_articles_with_language_slugs_editable(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    for tag in ["it", "pt-br", "und"] {
        let article = create(&pool, jane, tag, "und").await;
        let by_slug = ArticleLookup::Address {
            language: ContentLanguage::UNDETERMINED,
            slug: slug(tag),
        };
        assert_eq!(
            read_article(&pool, &by_slug).await.unwrap().article_id,
            article.article_id
        );

        let edited = publish_revision(
            &pool,
            &by_slug,
            article.revision_id,
            jane,
            &document("Edited."),
            &summary(),
            &publishing_limits(),
            Some(&LicenceReference::current()),
        )
        .await
        .unwrap();
        let draft = create_draft(
            &pool,
            jane,
            DraftTarget::Article {
                article_id: edited.article_id,
                base_revision_id: edited.revision_id,
            },
            document_value("Drafted."),
            RedactionGeneration::default(),
            &draft_limits(),
        )
        .await
        .unwrap();
        publish_draft(
            &pool,
            draft_reads(),
            jane,
            draft.metadata.id,
            draft.metadata.version,
            &summary(),
            &publishing_limits(),
            Some(&LicenceReference::current()),
        )
        .await
        .unwrap();
        change_article_language(&pool, &by_slug, language("und"), language("en"), None, jane)
            .await
            .unwrap();

        let current = read_article(&pool, &by_slug).await.unwrap();
        assert_eq!(current.slug, tag);
        assert_eq!(current.language, language("en"));
        assert_eq!(
            serde_json::to_value(&current.document).unwrap(),
            canonical("Drafted.")
        );
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_articles_of_a_language_in_order_on_every_page(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    for (article_slug, tag, minute) in [
        ("first", "de", 1),
        ("second", "en", 2),
        ("third", "de-AT", 3),
        ("fourth", "de", 4),
        ("fifth", "de-CH", 4),
        ("sixth", "zh-Hant", 5),
        ("seventh", "und", 6),
        ("eighth", "de", 7),
    ] {
        let article = create(&pool, jane, article_slug, tag).await;
        sqlx::query(
            "UPDATE articles
             SET updated_at = '2026-12-20 10:00:00+00'::timestamptz + make_interval(mins => $2)
             WHERE id = $1",
        )
        .bind(article.article_id)
        .bind(minute)
        .execute(&pool)
        .await
        .unwrap();
    }

    for (tag, expected) in [
        ("de", vec!["eighth", "fifth", "fourth", "third", "first"]),
        ("de-AT", vec!["third"]),
        ("de-DE", vec![]),
        ("zh", vec!["sixth"]),
        ("und", vec!["seventh"]),
    ] {
        let mut listed = Vec::new();
        let mut cursor = None;
        loop {
            let page = list_articles(&pool, Some(&filter(tag)), cursor, PageSize::new(2).unwrap())
                .await
                .unwrap();
            listed.extend(page.articles.into_iter().map(|article| article.slug));
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        assert_eq!(listed, expected, "{tag}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn picks_random_articles_from_every_variant_of_a_language(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    for (article_slug, tag, random_key) in [
        ("english", "en", 0.5),
        ("german", "de", 0.4),
        ("austrian", "de-AT", 0.999_999),
    ] {
        let article = create(&pool, jane, article_slug, tag).await;
        sqlx::query("UPDATE articles SET random_key = $2 WHERE id = $1")
            .bind(article.article_id)
            .bind(random_key)
            .execute(&pool)
            .await
            .unwrap();
    }

    let mut picked = BTreeSet::new();
    for _ in 0..100 {
        let article = find_random_article(&pool, Some(&filter("de")))
            .await
            .unwrap()
            .unwrap();
        picked.insert((article.slug, article.language.as_str()));
    }
    assert_eq!(
        picked,
        BTreeSet::from([
            ("austrian".to_owned(), "de-AT"),
            ("german".to_owned(), "de")
        ])
    );
    assert_eq!(
        find_random_article(&pool, Some(&filter("fr")))
            .await
            .unwrap(),
        None
    );
}

fn router(pool: PgPool) -> Router {
    build_router(AppState::new(
        pool,
        &RegistrationConfig::default(),
        &EmailVerificationConfig::default(),
        &SessionConfig::default(),
        &ArticleConfig::default(),
        TrustedProxies::default(),
        None,
    ))
}

struct ApiResponse {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
}

async fn get(router: &Router, path: &str, if_none_match: Option<&str>) -> ApiResponse {
    let mut request = Request::get(path);
    if let Some(tag) = if_none_match {
        request = request.header(IF_NONE_MATCH, tag);
    }
    let response = router
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    ApiResponse {
        status,
        headers,
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn serves_the_current_language_with_every_representation(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let first = create(&pool, jane, "rhemon", "und").await;
    publish(&pool, &first, jane, "Second.").await;
    let router = router(pool.clone());
    let revision = format!(
        "/api/v1/articles/rhemon/revisions/{}",
        first.revision_id.as_uuid()
    );
    let before = get(&router, &revision, None).await;
    assert_eq!(before.body["language"], "und");

    change(&pool, first.article_id, "und", "zh-Hant", jane)
        .await
        .unwrap();

    let tag = before.headers[ETAG].to_str().unwrap();
    let after = get(&router, &revision, Some(tag)).await;
    assert_eq!(after.status, StatusCode::OK);
    assert_eq!(after.body["language"], "zh-Hant");
    for (path, pointer) in [
        ("/api/v1/articles/rhemon", "/language"),
        ("/api/v1/articles/rhemon/revisions", "/language"),
        ("/api/v1/articles", "/articles/0/language"),
        ("/api/v1/articles?language=ZH", "/articles/0/language"),
        ("/api/v1/articles/random", "/article/language"),
        ("/api/v1/articles/random?language=zh", "/article/language"),
    ] {
        let response = get(&router, path, None).await;
        assert_eq!(response.status, StatusCode::OK, "{path}");
        assert_eq!(
            response.body.pointer(pointer),
            Some(&json!("zh-Hant")),
            "{path}"
        );
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_unknown_language_filters(pool: PgPool) {
    let router = router(pool);
    for path in ["/api/v1/articles", "/api/v1/articles/random"] {
        for tag in ["", "xx", "de-XX", "german", "de_AT"] {
            let response = get(&router, &format!("{path}?language={tag}"), None).await;
            assert_eq!(response.status, StatusCode::BAD_REQUEST, "{path} {tag}");
            assert_eq!(response.body["error"]["code"], "invalid_language");
        }
        let repeated = get(&router, &format!("{path}?language=de&language=en"), None).await;
        assert_eq!(repeated.status, StatusCode::BAD_REQUEST, "{path}");
        assert_eq!(repeated.body["error"]["code"], "invalid_query");
    }
    let random = get(&router, "/api/v1/articles/random?language=xx", None).await;
    assert_eq!(random.headers[CACHE_CONTROL], "no-store");
    let missing = get(&router, "/api/v1/articles/random?language=de", None).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.headers[CACHE_CONTROL], "no-store");
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_the_language_history_in_pages(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let article = create(&pool, jane, "rhemon", "und").await.article_id;
    let other = create(&pool, jane, "other", "und").await.article_id;
    change(&pool, article, "und", "de", jane).await.unwrap();
    change(&pool, other, "und", "fr", jane).await.unwrap();
    change(&pool, article, "de", "en", john).await.unwrap();
    change(&pool, article, "en", "de-AT", jane).await.unwrap();
    let router = router(pool);
    let path = "/api/v1/articles/de-AT:rhemon/language-changes";

    let first = get(&router, &format!("{path}?limit=2"), None).await;
    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(first.headers[CACHE_CONTROL], "public, max-age=60");
    assert_eq!(first.body["id"], json!(article.as_uuid()));
    assert_eq!(first.body["slug"], "rhemon");
    assert_eq!(first.body["language"], "de-AT");
    let newest = &first.body["changes"][0];
    assert_eq!(
        newest,
        &json!({
            "id": newest["id"],
            "previous_language": "en",
            "language": "de-AT",
            "changed_by": { "id": jane.as_uuid(), "username": "jane", "kind": "bot" },
            "created_at": newest["created_at"]
        })
    );
    assert!(newest["created_at"].as_str().unwrap().ends_with('Z'));
    assert_eq!(first.body["changes"][1]["changed_by"]["username"], "john");
    assert_eq!(first.body["changes"][1]["changed_by"]["kind"], "bot");
    assert_eq!(first.body["next_cursor"], first.body["changes"][1]["id"]);

    let cursor = first.body["next_cursor"].as_str().unwrap();
    let last = get(&router, &format!("{path}?limit=2&cursor={cursor}"), None).await;
    assert_eq!(last.body["changes"].as_array().unwrap().len(), 1);
    assert_eq!(last.body["changes"][0]["previous_language"], "und");
    assert_eq!(last.body["next_cursor"], Value::Null);

    let tag = first.headers[ETAG].to_str().unwrap();
    let unchanged = get(&router, &format!("{path}?limit=2"), Some(tag)).await;
    assert_eq!(unchanged.status, StatusCode::NOT_MODIFIED);
    for (query, code) in [
        ("?cursor=1", "invalid_cursor"),
        ("?limit=0", "invalid_limit"),
        ("?limit=1&limit=2", "invalid_query"),
    ] {
        let invalid = get(&router, &format!("{path}{query}"), None).await;
        assert_eq!(invalid.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(invalid.body["error"]["code"], code, "{query}");
    }
    let missing = get(&router, "/api/v1/articles/missing/language-changes", None).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

struct EarlierArticle {
    article_id: ArticleId,
    revision_id: RevisionId,
}

async fn insert_earlier_article(
    pool: &PgPool,
    author: IdentityId,
    article_slug: &str,
) -> EarlierArticle {
    let article_id = ArticleId::generate();
    let root = RevisionId::generate();
    let head = RevisionId::generate();
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO articles (id, slug, title, head_revision_id, updated_at)
         VALUES ($1, $2, 'Rhemon', $3, '2026-12-19 10:00:00+00')",
    )
    .bind(article_id)
    .bind(article_slug)
    .bind(head)
    .execute(&mut *transaction)
    .await
    .unwrap();
    for (revision, parent, body) in [(root, None, "First."), (head, Some(root), "Second.")] {
        sqlx::query(
            "INSERT INTO article_revisions
                 (id, article_id, parent_revision_id, author_identity_id, summary,
                  schema_version, document)
             VALUES ($1, $2, $3, $4, '', 1, $5)",
        )
        .bind(revision)
        .bind(article_id)
        .bind(parent)
        .bind(author)
        .bind(canonical(body))
        .execute(&mut *transaction)
        .await
        .unwrap();
    }
    transaction.commit().await.unwrap();
    EarlierArticle {
        article_id,
        revision_id: head,
    }
}

async fn insert_earlier_draft(
    pool: &PgPool,
    owner: IdentityId,
    article: Option<&EarlierArticle>,
    proposed_slug: Option<&str>,
) -> DraftId {
    let id = Uuid::now_v7();
    let document = canonical("Drafted.");
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO document_drafts
             (id, owner_id, kind, title, schema_version, document, document_bytes)
         VALUES ($1, $2, 'article', 'Rhemon', 1, $3, $4)",
    )
    .bind(id)
    .bind(owner)
    .bind(&document)
    .bind(i32::try_from(document.to_string().len()).unwrap())
    .execute(&mut *transaction)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO article_drafts
             (draft_id, kind, owner_id, article_id, base_revision_id, proposed_slug)
         VALUES ($1, 'article', $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(owner)
    .bind(article.map(|article| article.article_id))
    .bind(article.map(|article| article.revision_id))
    .bind(proposed_slug)
    .execute(&mut *transaction)
    .await
    .unwrap();
    transaction.commit().await.unwrap();
    DraftId::from(id)
}

async fn stored_content(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT concat_ws('|', 'article', id, slug, title, head_revision_id, search_version,
                          random_key, created_at, updated_at)
         FROM articles
         UNION ALL
         SELECT concat_ws('|', 'revision', id, article_id, parent_revision_id,
                          author_identity_id, created_at, md5(document::text))
         FROM article_revisions
         UNION ALL
         SELECT concat_ws('|', 'draft', id, version, updated_at, md5(document::text))
         FROM document_drafts
         UNION ALL
         SELECT concat_ws('|', 'outbox', article_id, search_version, available_at)
         FROM article_search_outbox
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn migrates_existing_articles_and_drafts_without_changing_them(pool: PgPool) {
    apply_migrations_before(&pool, ARTICLE_LANGUAGES_MIGRATION).await;
    let jane = insert_author(&pool, "jane").await;
    let article = insert_earlier_article(&pool, jane, "rhemon").await;
    let reserved = insert_earlier_article(&pool, jane, "it").await;
    let edit = insert_earlier_draft(&pool, jane, Some(&article), None).await;
    let reserved_edit = insert_earlier_draft(&pool, jane, Some(&reserved), None).await;
    let new_article = insert_earlier_draft(&pool, jane, None, Some("planned")).await;
    let before = stored_content(&pool).await;
    assert_eq!(before.len(), 11);

    apply_all_migrations(&pool).await;

    assert_eq!(stored_content(&pool).await, before);
    for published in [&article, &reserved] {
        let current = read(&pool, published.article_id).await;
        assert_eq!(current.revision.id, published.revision_id);
        assert_eq!(current.language, ContentLanguage::UNDETERMINED);
        assert!(history(&pool, published.article_id).await.is_empty());
    }
    for draft in [edit, reserved_edit, new_article] {
        let stored = find_draft(&pool, draft_reads(), jane, draft).await.unwrap();
        assert_eq!(stored.metadata.language, ContentLanguage::UNDETERMINED);
    }

    for draft in [edit, reserved_edit] {
        publish_draft(
            &pool,
            draft_reads(),
            jane,
            draft,
            DraftVersion::FIRST,
            &summary(),
            &publishing_limits(),
            Some(&LicenceReference::current()),
        )
        .await
        .unwrap();
    }
    change(&pool, reserved.article_id, "und", "it", jane)
        .await
        .unwrap();
    let corrected = read(&pool, reserved.article_id).await;
    assert_eq!(corrected.slug, "it");
    assert_eq!(corrected.language, language("it"));

    let saved = save_draft(
        &pool,
        draft_reads(),
        jane,
        new_article,
        DraftVersion::FIRST,
        document_value("Saved."),
        DraftChanges {
            language: Some(language("nl")),
            ..DraftChanges::default()
        },
        RedactionGeneration::default(),
        &draft_limits(),
    )
    .await
    .unwrap();
    publish_draft(
        &pool,
        draft_reads(),
        jane,
        new_article,
        saved.metadata.version,
        &summary(),
        &publishing_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .unwrap();
    let planned = read_article(&pool, &ArticleLookup::parse("nl:planned").unwrap())
        .await
        .unwrap();
    assert_eq!(planned.language, language("nl"));
}

// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{borrow::Cow, time::Duration};

use axum::{
    Router,
    body::Body,
    http::{
        HeaderMap, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, ETAG, IF_NONE_MATCH},
    },
};
use http_body_util::BodyExt;
use rhemon_api::licences::LicenceReference;
use rhemon_api::{
    accounts::IdentityId,
    app::build_router,
    articles::{
        ArticleCursor, ArticleId, ArticleLookup, ArticleRevision, ArticleSlug, ArticleSlugError,
        ArticleTitleError, CreateArticleError, FindArticleError, PageSize, PublishRevisionError,
        PublishedRevision, PublishingLimits, RevisionId, RevisionSummary, TextKind, create_article,
        find_article, find_random_article, find_revision, list_articles, list_revisions,
        publish_revision,
    },
    client_ip::TrustedProxies,
    config::{ArticleConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig},
    content_language::ContentLanguage,
    document_reads::DocumentReads,
    state::AppState,
};
use rhemon_core::document::{Document, ErrorCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const FOREIGN_KEY_VIOLATION: &str = "23503";
const RESTRICT_VIOLATION: &str = "23001";
const UNIQUE_VIOLATION: &str = "23505";
const CHECK_VIOLATION: &str = "23514";

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";
const WIDGET: &str = "00000000-0000-7000-8000-000000000005";

async fn read_article(
    pool: &PgPool,
    lookup: &ArticleLookup,
) -> Result<ArticleRevision, FindArticleError> {
    find_article(pool, &DocumentReads::default(), lookup)
        .await
        .map(|(article, _)| article)
}

async fn read_revision(
    pool: &PgPool,
    lookup: &ArticleLookup,
    revision: RevisionId,
) -> Result<ArticleRevision, FindArticleError> {
    find_revision(pool, &DocumentReads::default(), lookup, revision)
        .await
        .map(|(article, _)| article)
}

fn document_value(title: &str, body: &str) -> Value {
    json!({
        "schema": 1,
        "root": ROOT,
        "nodes": {
            ROOT: { "type": "article", "children": [HEADING, INTRO] },
            HEADING: { "type": "heading", "content": [{ "type": "text", "text": title }] },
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

fn with_widget(mut document: Value, question: &str) -> Value {
    document["nodes"][WIDGET] = json!({ "type": "poll", "question": question });
    document["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(WIDGET));
    document
}

fn document(title: &str, body: &str) -> Document {
    Document::from_value(document_value(title, body)).unwrap()
}

fn canonical(document: &Document) -> Value {
    serde_json::to_value(document).unwrap()
}

fn slug(input: &str) -> ArticleSlug {
    ArticleSlug::parse(input).unwrap()
}

fn summary(input: &str) -> RevisionSummary {
    RevisionSummary::parse(input).unwrap()
}

fn english() -> ContentLanguage {
    ContentLanguage::parse("en").unwrap()
}

fn by_slug(input: &str) -> ArticleLookup {
    ArticleLookup::Address {
        language: english(),
        slug: slug(input),
    }
}

fn database_error_code(error: &sqlx::Error) -> Option<String> {
    error.as_database_error()?.code().map(Cow::into_owned)
}

fn default_limits() -> PublishingLimits {
    PublishingLimits::from(&ArticleConfig::default())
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

async fn create(pool: &PgPool, author: IdentityId, article_slug: &str) -> PublishedRevision {
    create_article(
        pool,
        author,
        &slug(article_slug),
        english(),
        TextKind::Article,
        &document("Rhemon", "First version."),
        &summary("Create article"),
        &default_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .unwrap()
}

async fn publish(
    pool: &PgPool,
    published: &PublishedRevision,
    author: IdentityId,
    body: &str,
) -> Result<PublishedRevision, PublishRevisionError> {
    publish_revision(
        pool,
        &ArticleLookup::Id(published.article_id),
        published.revision_id,
        author,
        &document("Rhemon", body),
        &summary("Edit"),
        &default_limits(),
        Some(&LicenceReference::current()),
    )
    .await
}

async fn insert_revision_with_document(
    pool: &PgPool,
    published: &PublishedRevision,
    author: IdentityId,
    document: &Value,
) -> RevisionId {
    let id = RevisionId::generate();
    sqlx::query(
        "INSERT INTO article_revisions
             (id, article_id, parent_revision_id, author_identity_id, summary, schema_version,
              document)
         VALUES ($1, $2, $3, $4, '', 1, $5)",
    )
    .bind(id)
    .bind(published.article_id)
    .bind(published.revision_id)
    .bind(author)
    .bind(document)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("UPDATE articles SET head_revision_id = $1 WHERE id = $2")
        .bind(id)
        .bind(published.article_id)
        .execute(pool)
        .await
        .unwrap();
    id
}

#[sqlx::test(migrations = "../migrations")]
async fn creates_articles_readable_by_slug_and_identifier(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;

    assert_eq!(created.parent_id, None);
    assert_eq!(created.title.as_str(), "Rhemon");
    assert_eq!(created.article_id.as_uuid().get_version_num(), 7);

    let by_identifier = read_article(&pool, &ArticleLookup::Id(created.article_id))
        .await
        .unwrap();
    let by_slug = read_article(&pool, &by_slug("rhemon")).await.unwrap();
    assert_eq!(by_identifier, by_slug);

    assert_eq!(by_slug.article_id, created.article_id);
    assert_eq!(by_slug.slug, "rhemon");
    assert_eq!(by_slug.title, "Rhemon");
    assert_eq!(by_slug.revision.id, created.revision_id);
    assert_eq!(by_slug.revision.parent_id, None);
    assert_eq!(by_slug.revision.author.id, author);
    assert_eq!(by_slug.revision.author.username, "jane");
    assert_eq!(by_slug.revision.summary, "Create article");
    assert_eq!(
        by_slug.revision.created_at.len(),
        "2026-12-18T19:00:00Z".len()
    );
    assert!(by_slug.revision.created_at.ends_with('Z'));
    assert_eq!(by_slug.document, document("Rhemon", "First version."));

    let (title, stored): (String, Value) = sqlx::query_as(
        "SELECT articles.title, article_revisions.document
         FROM articles
         JOIN article_revisions ON article_revisions.id = articles.head_revision_id
         WHERE articles.id = $1",
    )
    .bind(created.article_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(title, "Rhemon");
    assert_eq!(stored, canonical(&document("Rhemon", "First version.")));
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_missing_articles(pool: PgPool) {
    assert!(matches!(
        read_article(&pool, &by_slug("missing")).await,
        Err(FindArticleError::NotFound)
    ));
    assert!(matches!(
        read_article(&pool, &ArticleLookup::Id(ArticleId::generate())).await,
        Err(FindArticleError::NotFound)
    ));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_taken_slugs(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    create(&pool, author, "rhemon").await;

    let result = create_article(
        &pool,
        author,
        &slug("rhemon"),
        english(),
        TextKind::Article,
        &document("Another", "Text."),
        &summary(""),
        &default_limits(),
        Some(&LicenceReference::current()),
    )
    .await;

    assert!(matches!(result, Err(CreateArticleError::SlugTaken)));
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM articles), (SELECT count(*) FROM article_revisions)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (1, 1));
}

#[sqlx::test(migrations = "../migrations")]
async fn slugs_must_not_resemble_identifiers(pool: PgPool) {
    let identifier = ArticleId::generate().as_uuid();
    assert_eq!(
        ArticleSlug::parse(&identifier.to_string()),
        Err(ArticleSlugError::ResemblesIdentifier)
    );
    assert_eq!(
        ArticleSlug::parse(&identifier.simple().to_string()),
        Err(ArticleSlugError::ResemblesIdentifier)
    );

    for invalid_slug in [
        identifier.to_string(),
        identifier.simple().to_string(),
        "Rhemon".to_owned(),
        "a--b".to_owned(),
        "a".repeat(101),
    ] {
        let error = sqlx::query(
            "INSERT INTO articles (id, slug, title, head_revision_id) VALUES ($1, $2, 'Title', $3)",
        )
        .bind(ArticleId::generate())
        .bind(&invalid_slug)
        .bind(RevisionId::generate())
        .execute(&pool)
        .await
        .unwrap_err();
        assert_eq!(
            database_error_code(&error).as_deref(),
            Some(CHECK_VIOLATION),
            "{invalid_slug}"
        );
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_titles_that_are_too_long(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;

    let result = create_article(
        &pool,
        author,
        &slug("long"),
        english(),
        TextKind::Article,
        &document(&"a".repeat(301), "Text."),
        &summary(""),
        &default_limits(),
        Some(&LicenceReference::current()),
    )
    .await;

    assert!(matches!(
        result,
        Err(CreateArticleError::InvalidTitle(ArticleTitleError::TooLong))
    ));
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_revisions_on_the_current_head(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let editor = insert_author(&pool, "john").await;
    let created = create(&pool, author, "rhemon").await;

    let published = publish_revision(
        &pool,
        &ArticleLookup::Id(created.article_id),
        created.revision_id,
        editor,
        &document("Rhemon encyclopedia", "Second version."),
        &summary("Rename"),
        &default_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .unwrap();

    assert_eq!(published.article_id, created.article_id);
    assert_eq!(published.parent_id, Some(created.revision_id));
    assert_eq!(published.title.as_str(), "Rhemon encyclopedia");
    assert!(published.revision_id > created.revision_id);

    let article = read_article(&pool, &by_slug("rhemon")).await.unwrap();
    assert_eq!(article.title, "Rhemon encyclopedia");
    assert_eq!(article.revision.id, published.revision_id);
    assert_eq!(article.revision.parent_id, Some(created.revision_id));
    assert_eq!(article.revision.author.username, "john");
    assert_eq!(article.revision.summary, "Rename");
    assert_eq!(
        article.document,
        document("Rhemon encyclopedia", "Second version.")
    );

    let title: String = sqlx::query_scalar("SELECT title FROM articles WHERE id = $1")
        .bind(created.article_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(title, "Rhemon encyclopedia");

    let root = read_revision(&pool, &by_slug("rhemon"), created.revision_id)
        .await
        .unwrap();
    assert_eq!(root.title, "Rhemon");
    assert_eq!(root.document, document("Rhemon", "First version."));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_publishing_on_a_stale_base(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;
    let first = publish(&pool, &created, author, "First edit.")
        .await
        .unwrap();

    let result = publish(&pool, &created, author, "Conflicting edit.").await;

    assert!(matches!(
        result,
        Err(PublishRevisionError::Conflict { head }) if head == first.revision_id
    ));
    let article = read_article(&pool, &by_slug("rhemon")).await.unwrap();
    assert_eq!(article.revision.id, first.revision_id);
    assert_eq!(article.document, document("Rhemon", "First edit."));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_publishing_to_missing_articles(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;
    let missing = PublishedRevision {
        article_id: ArticleId::generate(),
        ..created
    };

    let result = publish(&pool, &missing, author, "Edit.").await;

    assert!(matches!(result, Err(PublishRevisionError::NotFound)));
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_publishes_from_one_base_never_overwrite_each_other(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;

    let first = tokio::spawn({
        let pool = pool.clone();
        let created = created.clone();
        async move { publish(&pool, &created, author, "First edit.").await }
    });
    let second = tokio::spawn({
        let pool = pool.clone();
        let created = created.clone();
        async move { publish(&pool, &created, author, "Second edit.").await }
    });
    let results = [first.await.unwrap(), second.await.unwrap()];

    let winners: Vec<&PublishedRevision> = results.iter().filter_map(|r| r.as_ref().ok()).collect();
    assert_eq!(winners.len(), 1);
    let winner = winners[0].revision_id;
    assert!(results.iter().any(|result| matches!(
        result,
        Err(PublishRevisionError::Conflict { head }) if *head == winner
    )));

    let revisions: i64 =
        sqlx::query_scalar("SELECT count(*) FROM article_revisions WHERE article_id = $1")
            .bind(created.article_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(revisions, 2);
    let article = read_article(&pool, &by_slug("rhemon")).await.unwrap();
    assert_eq!(article.revision.id, winner);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_unknown_content_in_new_articles(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let document =
        Document::from_value(with_widget(document_value("Rhemon", "Text."), "Useful?")).unwrap();

    let result = create_article(
        &pool,
        author,
        &slug("rhemon"),
        english(),
        TextKind::Article,
        &document,
        &summary(""),
        &default_limits(),
        Some(&LicenceReference::current()),
    )
    .await;

    let Err(CreateArticleError::InvalidDocument(error)) = result else {
        panic!("unexpected result: {result:?}");
    };
    assert_eq!(error.code(), ErrorCode::UnknownContent);
    assert_eq!(error.location().unwrap().to_string(), WIDGET);
}

#[sqlx::test(migrations = "../migrations")]
async fn accepts_unknown_content_only_when_unchanged_from_the_base(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;
    let with_poll = with_widget(document_value("Rhemon", "Text."), "Useful?");
    let base = insert_revision_with_document(&pool, &created, author, &with_poll).await;
    let base = PublishedRevision {
        revision_id: base,
        ..created
    };

    let unchanged = Document::from_value(with_widget(
        document_value("Rhemon", "Edited text."),
        "Useful?",
    ))
    .unwrap();
    let accepted = publish_revision(
        &pool,
        &ArticleLookup::Id(base.article_id),
        base.revision_id,
        author,
        &unchanged,
        &summary("Edit text"),
        &default_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .unwrap();

    let changed = Document::from_value(with_widget(
        document_value("Rhemon", "Edited text."),
        "Helpful?",
    ))
    .unwrap();
    let mut added_field = with_widget(document_value("Rhemon", "Edited text."), "Useful?");
    added_field["nodes"][INTRO]["align"] = json!("center");
    let added_field = Document::from_value(added_field).unwrap();

    for document in [changed, added_field] {
        let result = publish_revision(
            &pool,
            &ArticleLookup::Id(base.article_id),
            accepted.revision_id,
            author,
            &document,
            &summary(""),
            &default_limits(),
            Some(&LicenceReference::current()),
        )
        .await;
        let Err(PublishRevisionError::InvalidDocument(error)) = result else {
            panic!("unexpected result: {result:?}");
        };
        assert_eq!(error.code(), ErrorCode::UnknownContent);
    }

    let article = read_article(&pool, &by_slug("rhemon")).await.unwrap();
    assert_eq!(article.revision.id, accepted.revision_id);
    assert_eq!(article.document, unchanged);
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_stored_documents_that_cannot_be_read(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;
    let mut unsupported = document_value("Rhemon", "Text.");
    unsupported["schema"] = json!(99);
    insert_revision_with_document(&pool, &created, author, &unsupported).await;

    let result = read_article(&pool, &by_slug("rhemon")).await;
    assert!(matches!(result, Err(FindArticleError::StoredDocument(_))));

    let root = read_revision(&pool, &by_slug("rhemon"), created.revision_id).await;
    assert!(root.is_ok());
}

#[sqlx::test(migrations = "../migrations")]
async fn finds_revisions_only_within_their_article(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let rhemon = create(&pool, author, "rhemon").await;
    create(&pool, author, "other").await;

    let result = read_revision(&pool, &by_slug("other"), rhemon.revision_id).await;

    assert!(matches!(result, Err(FindArticleError::NotFound)));
}

#[sqlx::test(migrations = "../migrations")]
async fn revisions_are_immutable(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;

    for statement in [
        "UPDATE article_revisions SET summary = 'Changed'",
        "UPDATE article_revisions SET document = '{}'::jsonb",
        "DELETE FROM article_revisions",
        "TRUNCATE article_revisions CASCADE",
    ] {
        let error = sqlx::query(statement).execute(&pool).await.unwrap_err();
        assert_eq!(
            database_error_code(&error).as_deref(),
            Some(RESTRICT_VIOLATION),
            "{statement}"
        );
    }

    let article = read_article(&pool, &ArticleLookup::Id(created.article_id))
        .await
        .unwrap();
    assert_eq!(article.revision.summary, "Create article");
}

#[sqlx::test(migrations = "../migrations")]
async fn revisions_stay_within_their_article(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let rhemon = create(&pool, author, "rhemon").await;
    let other = create(&pool, author, "other").await;

    let foreign_parent = sqlx::query(
        "INSERT INTO article_revisions
             (id, article_id, parent_revision_id, author_identity_id, summary, schema_version,
              document)
         VALUES ($1, $2, $3, $4, '', 1, '{}')",
    )
    .bind(RevisionId::generate())
    .bind(rhemon.article_id)
    .bind(other.revision_id)
    .bind(author)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        database_error_code(&foreign_parent).as_deref(),
        Some(FOREIGN_KEY_VIOLATION)
    );

    let second_root = sqlx::query(
        "INSERT INTO article_revisions
             (id, article_id, author_identity_id, summary, schema_version, document)
         VALUES ($1, $2, $3, '', 1, '{}')",
    )
    .bind(RevisionId::generate())
    .bind(rhemon.article_id)
    .bind(author)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        database_error_code(&second_root).as_deref(),
        Some(UNIQUE_VIOLATION)
    );

    let foreign_head = sqlx::query("UPDATE articles SET head_revision_id = $1 WHERE id = $2")
        .bind(other.revision_id)
        .bind(rhemon.article_id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        database_error_code(&foreign_head).as_deref(),
        Some(FOREIGN_KEY_VIOLATION)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_revisions_newest_first_with_cursor_pagination(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let mut head = create(&pool, author, "rhemon").await;
    let mut expected = vec![head.revision_id];
    for edit in 1..=4 {
        head = publish(&pool, &head, author, &format!("Edit {edit}."))
            .await
            .unwrap();
        expected.push(head.revision_id);
    }
    expected.reverse();
    let page_size = PageSize::new(2).unwrap();

    let mut listed = Vec::new();
    let mut cursor = None;
    let mut pages = 0;
    loop {
        let page = list_revisions(&pool, &by_slug("rhemon"), cursor, page_size)
            .await
            .unwrap();
        pages += 1;
        listed.extend(page.revisions.iter().map(|revision| revision.id));
        match page.next_cursor {
            Some(next) => {
                assert_eq!(page.revisions.len(), 2);
                assert_eq!(page.revisions.last().unwrap().id, next);
                cursor = Some(next);
            }
            None => break,
        }
    }

    assert_eq!(listed, expected);
    assert_eq!(pages, 3);

    let all = list_revisions(&pool, &by_slug("rhemon"), None, PageSize::new(5).unwrap())
        .await
        .unwrap();
    assert_eq!(all.revisions.len(), 5);
    assert_eq!(all.next_cursor, None);
    assert_eq!(all.revisions[0].parent_id, Some(expected[1]));
    assert_eq!(all.revisions[4].parent_id, None);

    assert!(matches!(
        list_revisions(&pool, &by_slug("missing"), None, page_size).await,
        Err(FindArticleError::NotFound)
    ));
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_revisions_with_the_current_head_on_every_page(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;
    let renamed = publish_revision(
        &pool,
        &by_slug("rhemon"),
        created.revision_id,
        author,
        &document("Rhemon Encyclopedia", "Renamed."),
        &summary("Rename"),
        &default_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .unwrap();
    let page_size = PageSize::new(1).unwrap();

    let first = list_revisions(&pool, &by_slug("rhemon"), None, page_size)
        .await
        .unwrap();
    let second = list_revisions(&pool, &by_slug("rhemon"), first.next_cursor, page_size)
        .await
        .unwrap();

    for page in [&first, &second] {
        assert_eq!(page.head_revision_id, renamed.revision_id);
        assert_eq!(page.title, "Rhemon Encyclopedia");
    }
    assert_eq!(second.revisions[0].id, created.revision_id);
    assert_eq!(second.next_cursor, None);
}

async fn set_updated_at(pool: &PgPool, article: ArticleId, timestamp: &str) {
    sqlx::query("UPDATE articles SET updated_at = $2::timestamptz WHERE id = $1")
        .bind(article)
        .bind(timestamp)
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_articles_by_latest_update_with_cursor_pagination(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let mut tied = Vec::new();
    for article_slug in ["alpha", "beta", "gamma"] {
        let article = create(&pool, author, article_slug).await;
        set_updated_at(&pool, article.article_id, "2026-12-18 10:00:00.123456+00").await;
        tied.push(article.article_id);
    }
    let older = create(&pool, author, "delta").await;
    set_updated_at(&pool, older.article_id, "2026-12-18 10:00:00.123455+00").await;
    let newer = create(&pool, author, "epsilon").await;
    set_updated_at(&pool, newer.article_id, "2026-12-18 10:00:00.123457+00").await;
    tied.sort_by_key(|id| std::cmp::Reverse(id.as_uuid()));
    let mut expected = vec![newer.article_id];
    expected.extend(tied);
    expected.push(older.article_id);
    let page_size = PageSize::new(2).unwrap();

    let mut listed = Vec::new();
    let mut cursor = None;
    let mut pages = 0;
    loop {
        let page = list_articles(&pool, None, cursor, page_size).await.unwrap();
        pages += 1;
        listed.extend(page.articles.iter().map(|article| article.article_id));
        match page.next_cursor {
            Some(next) => {
                assert_eq!(page.articles.len(), 2);
                let reparsed = ArticleCursor::parse(&next.to_string()).unwrap();
                cursor = Some(reparsed);
            }
            None => break,
        }
    }

    assert_eq!(listed, expected);
    assert_eq!(pages, 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_articles_with_their_current_head_revision(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let created = create(&pool, jane, "rhemon").await;
    let edited = publish_revision(
        &pool,
        &by_slug("rhemon"),
        created.revision_id,
        john,
        &document("Rhemon Encyclopedia", "Edited."),
        &summary("Rename"),
        &default_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .unwrap();
    let other = create(&pool, jane, "other").await;
    set_updated_at(&pool, other.article_id, "2000-01-01 00:00:00+00").await;

    let page = list_articles(&pool, None, None, PageSize::default())
        .await
        .unwrap();

    assert_eq!(page.next_cursor, None);
    assert_eq!(page.articles.len(), 2);
    let article = &page.articles[0];
    assert_eq!(article.article_id, created.article_id);
    assert_eq!(article.slug, "rhemon");
    assert_eq!(article.title, "Rhemon Encyclopedia");
    assert_eq!(article.revision.id, edited.revision_id);
    assert_eq!(article.revision.parent_id, Some(created.revision_id));
    assert_eq!(article.revision.author.username, "john");
    assert_eq!(article.revision.summary, "Rename");
    assert_eq!(article.updated_at, article.revision.created_at);
    let root = list_revisions(
        &pool,
        &by_slug("rhemon"),
        Some(edited.revision_id),
        PageSize::default(),
    )
    .await
    .unwrap();
    assert_eq!(article.created_at, root.revisions[0].created_at);
    assert_eq!(page.articles[1].article_id, other.article_id);
    assert_eq!(page.articles[1].updated_at, "2000-01-01T00:00:00Z");
}

#[sqlx::test(migrations = "../migrations")]
async fn finds_no_articles_in_an_empty_encyclopedia(pool: PgPool) {
    let page = list_articles(&pool, None, None, PageSize::default())
        .await
        .unwrap();
    assert!(page.articles.is_empty());
    assert_eq!(page.next_cursor, None);
    assert_eq!(find_random_article(&pool, None).await.unwrap(), None);
}

#[sqlx::test(migrations = "../migrations")]
async fn picks_random_articles_on_both_sides_of_the_random_point(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let only = create(&pool, author, "rhemon").await;

    for random_key in [0.0, 0.999_999_999] {
        sqlx::query("UPDATE articles SET random_key = $1")
            .bind(random_key)
            .execute(&pool)
            .await
            .unwrap();
        for _ in 0..5 {
            let article = find_random_article(&pool, None).await.unwrap().unwrap();
            assert_eq!(article.article_id, only.article_id);
            assert_eq!(article.slug, "rhemon");
        }
    }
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
    body: Vec<u8>,
}

impl ApiResponse {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }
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
    ApiResponse {
        status: response.status(),
        headers: response.headers().clone(),
        body: response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn serves_articles_with_cache_headers(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;
    let router = router(pool);

    let response = get(&router, "/api/v1/articles/en:rhemon", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.headers[CONTENT_TYPE], "application/json");
    assert_eq!(response.headers[CACHE_CONTROL], "public, max-age=60");
    let etag = response.headers[ETAG].to_str().unwrap().to_owned();
    assert_eq!(etag.len(), 66);
    assert!(etag.starts_with('"') && etag.ends_with('"'));

    let body = response.json();
    let created_at = body["revision"]["created_at"].clone();
    assert!(created_at.is_string());
    assert_eq!(
        body,
        json!({
            "id": created.article_id.as_uuid(),
            "slug": "rhemon",
            "language": "en",
            "text_kind": "article",
            "title": "Rhemon",
            "revision": {
                "id": created.revision_id.as_uuid(),
                "parent_id": null,
                "author": { "id": author.as_uuid(), "username": "jane", "kind": "bot" },
                "summary": "Create article",
                "created_at": created_at,
                "restored_from": null,
                "reverted_revision_id": null,
                "licence": { "key": "CC-BY-SA-4.0", "terms_version": "1" },
                "redacted_at": null,
                "summary_redacted": false
            },
            "title_redacted": false,
            "translation_source": null,
            "document": canonical(&document("Rhemon", "First version.")),
            "redaction_generation": 0
        })
    );

    let by_identifier = get(
        &router,
        &format!("/api/v1/articles/{}", created.article_id.as_uuid()),
        None,
    )
    .await;
    assert_eq!(by_identifier.status, StatusCode::OK);
    assert_eq!(by_identifier.body, response.body);
    assert_eq!(by_identifier.headers[ETAG], etag.as_str());
}

#[sqlx::test(migrations = "../migrations")]
async fn answers_matching_entity_tags_with_not_modified(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;
    let router = router(pool.clone());
    let first = get(&router, "/api/v1/articles/en:rhemon", None).await;
    let etag = first.headers[ETAG].to_str().unwrap().to_owned();

    let cached = get(&router, "/api/v1/articles/en:rhemon", Some(&etag)).await;
    assert_eq!(cached.status, StatusCode::NOT_MODIFIED);
    assert!(cached.body.is_empty());
    assert_eq!(cached.headers[ETAG], etag.as_str());
    assert_eq!(cached.headers[CACHE_CONTROL], "public, max-age=60");

    publish(&pool, &created, author, "Edited.").await.unwrap();
    let changed = get(&router, "/api/v1/articles/en:rhemon", Some(&etag)).await;
    assert_eq!(changed.status, StatusCode::OK);
    assert_ne!(changed.headers[ETAG], etag.as_str());
}

#[sqlx::test(migrations = "../migrations")]
async fn serves_individual_revisions(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;
    let edited = publish(&pool, &created, author, "Edited.").await.unwrap();
    let router = router(pool);

    let response = get(
        &router,
        &format!(
            "/api/v1/articles/en:rhemon/revisions/{}",
            created.revision_id.as_uuid()
        ),
        None,
    )
    .await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.headers[CACHE_CONTROL], "public, max-age=60");
    let body = response.json();
    assert_eq!(body["id"], json!(created.article_id.as_uuid()));
    assert_eq!(body["revision"]["id"], json!(created.revision_id.as_uuid()));
    assert_eq!(
        body["document"],
        canonical(&document("Rhemon", "First version."))
    );

    let head = get(
        &router,
        &format!(
            "/api/v1/articles/en:rhemon/revisions/{}",
            edited.revision_id.as_uuid()
        ),
        None,
    )
    .await;
    let article = get(&router, "/api/v1/articles/en:rhemon", None).await;
    assert_eq!(head.body, article.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn serves_revision_lists(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;
    let edited = publish(&pool, &created, author, "Edited.").await.unwrap();
    let router = router(pool);

    let first = get(
        &router,
        "/api/v1/articles/en:rhemon/revisions?limit=1",
        None,
    )
    .await;
    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(first.headers[CACHE_CONTROL], "public, max-age=60");
    assert!(first.headers.contains_key(ETAG));
    let body = first.json();
    assert_eq!(body["revisions"].as_array().unwrap().len(), 1);
    assert_eq!(
        body["revisions"][0]["id"],
        json!(edited.revision_id.as_uuid())
    );
    assert_eq!(
        body["revisions"][0]["parent_id"],
        json!(created.revision_id.as_uuid())
    );
    assert_eq!(body["revisions"][0]["author"]["username"], "jane");
    assert_eq!(body["revisions"][0]["summary"], "Edit");
    assert!(body["revisions"][0]["created_at"].is_string());
    assert!(body["revisions"][0].get("document").is_none());
    assert_eq!(body["next_cursor"], json!(edited.revision_id.as_uuid()));

    let second = get(
        &router,
        &format!(
            "/api/v1/articles/en:rhemon/revisions?limit=1&cursor={}",
            edited.revision_id.as_uuid()
        ),
        None,
    )
    .await
    .json();
    assert_eq!(
        second["revisions"][0]["id"],
        json!(created.revision_id.as_uuid())
    );
    assert_eq!(second["next_cursor"], Value::Null);
    for page in [&body, &second] {
        assert_eq!(
            page["head_revision_id"],
            json!(edited.revision_id.as_uuid())
        );
        assert_eq!(page["title"], "Rhemon");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn serves_article_lists(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let older = create(&pool, author, "older").await;
    set_updated_at(&pool, older.article_id, "2026-01-01 00:00:00+00").await;
    let newer = create(&pool, author, "newer").await;
    let router = router(pool.clone());

    let first = get(&router, "/api/v1/articles?limit=1", None).await;
    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(first.headers[CONTENT_TYPE], "application/json");
    assert_eq!(first.headers[CACHE_CONTROL], "public, max-age=60");
    let etag = first.headers[ETAG].to_str().unwrap().to_owned();
    let body = first.json();
    let created_at = body["articles"][0]["created_at"].clone();
    let next_cursor = body["next_cursor"].as_str().unwrap().to_owned();
    assert_eq!(
        body,
        json!({
            "articles": [{
                "id": newer.article_id.as_uuid(),
                "slug": "newer",
                "language": "en",
                "text_kind": "article",
                "title": "Rhemon",
                "title_redacted": false,
                "created_at": created_at,
                "updated_at": created_at,
                "revision": {
                    "id": newer.revision_id.as_uuid(),
                    "parent_id": null,
                    "author": { "id": author.as_uuid(), "username": "jane", "kind": "bot" },
                    "summary": "Create article",
                    "created_at": created_at,
                    "restored_from": null,
                    "reverted_revision_id": null,
                    "licence": { "key": "CC-BY-SA-4.0", "terms_version": "1" },
                    "redacted_at": null,
                    "summary_redacted": false
                }
            }],
            "next_cursor": next_cursor
        })
    );

    let cached = get(&router, "/api/v1/articles?limit=1", Some(&etag)).await;
    assert_eq!(cached.status, StatusCode::NOT_MODIFIED);

    let second = get(
        &router,
        &format!("/api/v1/articles?limit=1&cursor={next_cursor}"),
        None,
    )
    .await
    .json();
    assert_eq!(
        second["articles"][0]["id"],
        json!(older.article_id.as_uuid())
    );
    assert_eq!(second["articles"][0]["updated_at"], "2026-01-01T00:00:00Z");
    assert_eq!(second["next_cursor"], Value::Null);

    publish(&pool, &older, author, "Edited.").await.unwrap();
    let reordered = get(&router, "/api/v1/articles?limit=1", Some(&etag)).await;
    assert_eq!(reordered.status, StatusCode::OK);
    assert_eq!(
        reordered.json()["articles"][0]["id"],
        json!(older.article_id.as_uuid())
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn serves_empty_article_lists(pool: PgPool) {
    let response = get(&router(pool), "/api/v1/articles", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.headers[CACHE_CONTROL], "public, max-age=60");
    assert_eq!(
        response.json(),
        json!({ "articles": [], "next_cursor": null })
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_article_list_parameters(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;
    let router = router(pool);
    let id = created.article_id.as_uuid().simple();

    for (query, code) in [
        ("limit=0", "invalid_limit"),
        ("limit=101", "invalid_limit"),
        ("limit=-1", "invalid_limit"),
        ("limit=ten", "invalid_limit"),
        ("limit=1&limit=2", "invalid_query"),
        ("cursor=", "invalid_cursor"),
        ("cursor=rhemon", "invalid_cursor"),
        ("cursor=1797552000123456", "invalid_cursor"),
        ("cursor=1797552000123456.rhemon", "invalid_cursor"),
        (&format!("cursor=-1.{id}"), "invalid_cursor"),
        (
            &format!("cursor=9223372036854775807.{id}"),
            "invalid_cursor",
        ),
    ] {
        let response = get(&router, &format!("/api/v1/articles?{query}"), None).await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(response.json()["error"]["code"], code, "{query}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn serves_random_articles_without_caching(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let mut created = Vec::new();
    for article_slug in ["alpha", "beta", "gamma"] {
        created.push(create(&pool, author, article_slug).await.article_id);
    }
    let router = router(pool);

    for _ in 0..10 {
        let response = get(&router, "/api/v1/articles/random", None).await;
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(response.headers[CACHE_CONTROL], "no-store");
        assert!(!response.headers.contains_key(ETAG));
        let body = response.json();
        let article = body["article"].as_object().unwrap();
        assert_eq!(article.len(), 3);
        let id = ArticleId::from(uuid::Uuid::try_parse(article["id"].as_str().unwrap()).unwrap());
        let position = created.iter().position(|created| *created == id).unwrap();
        assert_eq!(article["slug"], ["alpha", "beta", "gamma"][position]);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn answers_random_requests_without_articles_with_not_found(pool: PgPool) {
    let response = get(&router(pool), "/api/v1/articles/random", None).await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert_eq!(response.headers[CACHE_CONTROL], "no-store");
    assert_eq!(response.json()["error"]["code"], "not_found");
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_revision_list_parameters(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    create(&pool, author, "rhemon").await;
    let router = router(pool);

    for (query, code) in [
        ("limit=0", "invalid_limit"),
        ("limit=101", "invalid_limit"),
        ("limit=ten", "invalid_limit"),
        ("cursor=", "invalid_cursor"),
        ("cursor=not-a-revision", "invalid_cursor"),
    ] {
        let response = get(
            &router,
            &format!("/api/v1/articles/en:rhemon/revisions?{query}"),
            None,
        )
        .await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(response.json()["error"]["code"], code, "{query}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn answers_missing_articles_and_revisions_with_not_found(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let rhemon = create(&pool, author, "rhemon").await;
    create(&pool, author, "other").await;
    let router = router(pool);

    for path in [
        "/api/v1/articles/en:missing".to_owned(),
        "/api/v1/articles/Not%20A%20Slug".to_owned(),
        format!("/api/v1/articles/{}", ArticleId::generate().as_uuid()),
        "/api/v1/articles/en:missing/revisions".to_owned(),
        format!(
            "/api/v1/articles/en:other/revisions/{}",
            rhemon.revision_id.as_uuid()
        ),
        "/api/v1/articles/en:rhemon/revisions/not-a-revision".to_owned(),
    ] {
        let response = get(&router, &path, None).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(response.json()["error"]["code"], "not_found", "{path}");
        assert!(!response.headers.contains_key(CACHE_CONTROL), "{path}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn hides_unreadable_stored_documents_behind_internal_errors(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create(&pool, author, "rhemon").await;
    let mut unsupported = document_value("Rhemon", "Secret text.");
    unsupported["schema"] = json!(99);
    insert_revision_with_document(&pool, &created, author, &unsupported).await;
    let router = router(pool);

    let response = get(&router, "/api/v1/articles/en:rhemon", None).await;

    assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(response.json()["error"]["code"], "internal_error");
    assert!(!String::from_utf8(response.body).unwrap().contains("Secret"));
}

fn limits(creations: u32, revisions: u32, stored_bytes: u64) -> PublishingLimits {
    PublishingLimits {
        creations,
        revisions,
        stored_bytes,
        ..default_limits()
    }
}

async fn create_limited(
    pool: &PgPool,
    author: IdentityId,
    article_slug: &str,
    limits: &PublishingLimits,
) -> Result<PublishedRevision, CreateArticleError> {
    create_article(
        pool,
        author,
        &slug(article_slug),
        english(),
        TextKind::Article,
        &document("Rhemon", "First version."),
        &summary(""),
        limits,
        Some(&LicenceReference::current()),
    )
    .await
}

async fn publish_limited(
    pool: &PgPool,
    published: &PublishedRevision,
    document: &Document,
    limits: &PublishingLimits,
) -> Result<PublishedRevision, PublishRevisionError> {
    let author: IdentityId =
        sqlx::query_scalar("SELECT author_identity_id FROM article_revisions WHERE id = $1")
            .bind(published.revision_id)
            .fetch_one(pool)
            .await
            .unwrap();
    publish_revision(
        pool,
        &ArticleLookup::Id(published.article_id),
        published.revision_id,
        author,
        document,
        &summary(""),
        limits,
        Some(&LicenceReference::current()),
    )
    .await
}

async fn revision_count(pool: &PgPool, author: IdentityId) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM article_revisions WHERE author_identity_id = $1")
        .bind(author)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_article_creations_per_account(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let other = insert_author(&pool, "john").await;
    let limits = limits(2, 100, u64::MAX);
    let first = create_limited(&pool, author, "first", &limits)
        .await
        .unwrap();
    create_limited(&pool, author, "second", &limits)
        .await
        .unwrap();

    let result = create_limited(&pool, author, "third", &limits).await;

    let Err(CreateArticleError::LimitExceeded(exceeded)) = result else {
        panic!("unexpected result: {result:?}");
    };
    assert!(exceeded.retry_after > Duration::ZERO);
    assert!(exceeded.retry_after <= limits.window);
    assert_eq!(revision_count(&pool, author).await, 2);
    create_limited(&pool, other, "third", &limits)
        .await
        .unwrap();
    publish_limited(&pool, &first, &document("Rhemon", "Edit."), &limits)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_published_revisions_per_account(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let other = insert_author(&pool, "john").await;
    let limits = limits(100, 3, u64::MAX);
    let created = create_limited(&pool, author, "rhemon", &limits)
        .await
        .unwrap();
    let second = publish_limited(&pool, &created, &document("Rhemon", "Two."), &limits)
        .await
        .unwrap();
    let third = publish_limited(&pool, &second, &document("Rhemon", "Three."), &limits)
        .await
        .unwrap();

    let result = publish_limited(&pool, &third, &document("Rhemon", "Four."), &limits).await;

    assert!(matches!(
        result,
        Err(PublishRevisionError::LimitExceeded(_))
    ));
    assert!(matches!(
        create_limited(&pool, author, "other", &limits).await,
        Err(CreateArticleError::LimitExceeded(_))
    ));
    assert_eq!(
        read_article(&pool, &by_slug("rhemon"))
            .await
            .unwrap()
            .revision
            .id,
        third.revision_id
    );
    let foreign = create_limited(&pool, other, "foreign", &limits)
        .await
        .unwrap();
    publish_limited(&pool, &foreign, &document("Rhemon", "Two."), &limits)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_stored_snapshot_bytes_per_account(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let created = create_limited(&pool, author, "rhemon", &default_limits())
        .await
        .unwrap();
    let stored: i64 = sqlx::query_scalar(
        "SELECT sum(pg_column_size(document))::int8 FROM article_revisions
         WHERE author_identity_id = $1",
    )
    .bind(author)
    .fetch_one(&pool)
    .await
    .unwrap();
    let next = document("Rhemon", &"Long text. ".repeat(50));
    let next_bytes = u64::try_from(serde_json::to_string(&next).unwrap().len()).unwrap();
    let quota = u64::try_from(stored).unwrap() + next_bytes;

    let result = publish_limited(&pool, &created, &next, &limits(100, 100, quota - 1)).await;
    let Err(PublishRevisionError::LimitExceeded(exceeded)) = result else {
        panic!("unexpected result: {result:?}");
    };
    assert!(exceeded.retry_after <= default_limits().stored_bytes_window);
    assert_eq!(revision_count(&pool, author).await, 1);

    let published = publish_limited(&pool, &created, &next, &limits(100, 100, quota))
        .await
        .unwrap();
    let rejected = publish_limited(
        &pool,
        &published,
        &document("Rhemon", "Short."),
        &limits(100, 100, quota),
    )
    .await;
    assert!(matches!(
        rejected,
        Err(PublishRevisionError::LimitExceeded(_))
    ));
}

#[sqlx::test(migrations = "../migrations")]
async fn ignores_revisions_outside_the_window(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let hourly = limits(1, 1, u64::MAX);
    create_limited(&pool, author, "first", &hourly)
        .await
        .unwrap();
    assert!(matches!(
        create_limited(&pool, author, "second", &hourly).await,
        Err(CreateArticleError::LimitExceeded(_))
    ));

    tokio::time::sleep(Duration::from_millis(50)).await;
    let short_window = PublishingLimits {
        window: Duration::from_millis(10),
        ..hourly
    };
    create_limited(&pool, author, "second", &short_window)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn serializes_concurrent_creations_of_one_author(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let limits = limits(3, 100, u64::MAX);

    let attempts = (0..8).map(|index| {
        let pool = pool.clone();
        let limits = limits.clone();
        tokio::spawn(async move {
            create_limited(&pool, author, &format!("article-{index}"), &limits).await
        })
    });
    let mut created = 0;
    for attempt in attempts.collect::<Vec<_>>() {
        match attempt.await.unwrap() {
            Ok(_) => created += 1,
            Err(CreateArticleError::LimitExceeded(_)) => {}
            Err(error) => panic!("unexpected error: {error:?}"),
        }
    }

    assert_eq!(created, 3);
    assert_eq!(revision_count(&pool, author).await, 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn serializes_concurrent_publishes_of_one_author(pool: PgPool) {
    let author = insert_author(&pool, "jane").await;
    let mut articles = Vec::new();
    for index in 0..4 {
        articles.push(create(&pool, author, &format!("article-{index}")).await);
    }
    let limits = limits(100, 6, u64::MAX);

    let attempts: Vec<_> = articles
        .into_iter()
        .map(|article| {
            let pool = pool.clone();
            let limits = limits.clone();
            tokio::spawn(async move {
                publish_limited(&pool, &article, &document("Rhemon", "Edit."), &limits).await
            })
        })
        .collect();
    let mut published = 0;
    for attempt in attempts {
        match attempt.await.unwrap() {
            Ok(_) => published += 1,
            Err(PublishRevisionError::LimitExceeded(_)) => {}
            Err(error) => panic!("unexpected error: {error:?}"),
        }
    }

    assert_eq!(published, 2);
    assert_eq!(revision_count(&pool, author).await, 6);
}

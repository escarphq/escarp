// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{collections::HashSet, path::Path, pin::Pin, time::Duration};

use axum::{
    Router,
    body::Body,
    http::{
        HeaderMap, Request, StatusCode,
        header::{CACHE_CONTROL, ETAG, IF_NONE_MATCH, RETRY_AFTER, SET_COOKIE},
    },
};
use escarp_api::{
    accounts::IdentityId,
    app::build_router,
    articles::{
        ArticleId, ArticleLookup, ArticleSearch, ArticleSearchPage, ArticleSlug, IndexingSummary,
        PublishRevisionError, PublishedRevision, PublishingLimits, RevisionId, RevisionSummary,
        SearchCursor, SearchPageSize, create_article, index_outdated_articles, publish_revision,
        search_articles,
    },
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, DraftConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig,
    },
    drafts::{DraftChanges, DraftLimits, DraftTarget, create_draft, publish_draft, save_draft},
    state::AppState,
};
use escarp_core::document::Document;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{
    PgConnection, PgPool,
    error::BoxDynError,
    migrate::{Migration, MigrationSource, Migrator},
};
use tower::ServiceExt;
use uuid::Uuid;

const SEARCH_MIGRATION: i64 = 20_261_219_100_000;

struct DocumentBuilder {
    nodes: serde_json::Map<String, Value>,
    children: Vec<Value>,
}

fn new_id() -> String {
    Uuid::now_v7().to_string()
}

fn text(content: &str) -> Value {
    json!([{ "type": "text", "text": content }])
}

fn paragraph(content: &str) -> Value {
    json!({
        "type": "text",
        "blocks": [{ "type": "paragraph", "id": new_id(), "content": text(content) }]
    })
}

impl DocumentBuilder {
    fn new(title: &str) -> Self {
        let mut builder = Self {
            nodes: serde_json::Map::new(),
            children: Vec::new(),
        };
        builder.push(json!({ "type": "heading", "content": text(title) }));
        builder
    }

    fn add(&mut self, node: Value) -> String {
        let id = new_id();
        self.nodes.insert(id.clone(), node);
        id
    }

    fn push(&mut self, node: Value) -> &mut Self {
        let id = self.add(node);
        self.children.push(json!(id));
        self
    }

    fn section(&mut self, heading: &str, body: &str) -> &mut Self {
        let heading = self.add(json!({ "type": "heading", "content": text(heading) }));
        let body = self.add(paragraph(body));
        self.push(json!({ "type": "section", "children": [heading, body] }))
    }

    fn build(&mut self) -> Document {
        Document::from_value(self.build_value()).unwrap()
    }

    fn build_value(&mut self) -> Value {
        let root = new_id();
        self.nodes.insert(
            root.clone(),
            json!({ "type": "article", "children": self.children }),
        );
        json!({ "schema": 1, "root": root, "nodes": self.nodes })
    }
}

fn document(title: &str, body: &str) -> Document {
    DocumentBuilder::new(title).push(paragraph(body)).build()
}

fn summary() -> RevisionSummary {
    RevisionSummary::parse("").unwrap()
}

fn slug(input: &str) -> ArticleSlug {
    ArticleSlug::parse(input).unwrap()
}

fn unlimited() -> PublishingLimits {
    PublishingLimits {
        creations: u32::MAX,
        revisions: u32::MAX,
        stored_bytes: u64::MAX,
        ..PublishingLimits::from(&ArticleConfig::default())
    }
}

async fn insert_author(pool: &PgPool) -> IdentityId {
    let id = IdentityId::generate();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', 'jane')")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn create(
    pool: &PgPool,
    author: IdentityId,
    article_slug: &str,
    document: &Document,
) -> PublishedRevision {
    create_article(
        pool,
        author,
        &slug(article_slug),
        document,
        &summary(),
        &unlimited(),
    )
    .await
    .unwrap()
}

async fn publish(
    pool: &PgPool,
    author: IdentityId,
    base: &PublishedRevision,
    document: &Document,
) -> Result<PublishedRevision, PublishRevisionError> {
    publish_revision(
        pool,
        &ArticleLookup::Id(base.article_id),
        base.revision_id,
        author,
        document,
        &summary(),
        &unlimited(),
    )
    .await
}

async fn search_page(
    pool: &PgPool,
    query: &str,
    after: Option<SearchCursor>,
    limit: &str,
) -> ArticleSearchPage {
    search_articles(
        pool,
        &ArticleSearch::parse(query).unwrap(),
        after,
        SearchPageSize::parse(Some(limit)).unwrap(),
    )
    .await
    .unwrap()
}

async fn search(pool: &PgPool, query: &str) -> Vec<String> {
    search_page(pool, query, None, "50")
        .await
        .articles
        .into_iter()
        .map(|article| article.slug)
        .collect()
}

async fn entry_revision(pool: &PgPool, article: ArticleId) -> Option<RevisionId> {
    sqlx::query_scalar("SELECT revision_id FROM article_search_entries WHERE article_id = $1")
        .bind(article)
        .fetch_optional(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn prefers_exact_titles_then_title_matches(pool: PgPool) {
    let author = insert_author(&pool).await;
    for (article_slug, title, body) in [
        (
            "body",
            "Mountains",
            "Granite, granite, granite and more granite.",
        ),
        ("inner", "The colours of granite", "Text."),
        ("longer-word", "Granites", "Text."),
        ("start", "Granite quarry", "Text."),
        ("punctuated", "“Granite”", "Text."),
        ("exact", "Granite", "Text."),
        ("unrelated", "Basalt", "Text."),
    ] {
        create(&pool, author, article_slug, &document(title, body)).await;
    }

    let found = search(&pool, "GRANITE").await;

    assert_eq!(found[..3], ["exact", "punctuated", "start"]);
    assert_eq!(
        found[3..5].iter().collect::<HashSet<_>>(),
        ["inner".to_owned(), "longer-word".to_owned()]
            .iter()
            .collect()
    );
    assert_eq!(found[5..], ["body"]);
}

#[sqlx::test(migrations = "../migrations")]
async fn ranks_headings_above_body_text(pool: PgPool) {
    let author = insert_author(&pool).await;
    let in_body = DocumentBuilder::new("First")
        .section("History", "About erosion here.")
        .build();
    let in_heading = DocumentBuilder::new("Second")
        .section("Erosion", "About history here.")
        .build();
    create(&pool, author, "body", &in_body).await;
    create(&pool, author, "heading", &in_heading).await;

    assert_eq!(search(&pool, "erosion").await, ["heading", "body"]);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_every_word_and_matches_prefixes(pool: PgPool) {
    let author = insert_author(&pool).await;
    create(
        &pool,
        author,
        "eruption",
        &document("Eruption", "Volcanoes emit ash."),
    )
    .await;
    create(
        &pool,
        author,
        "google",
        &document("Google", "A search engine."),
    )
    .await;

    assert_eq!(search(&pool, "volcano ash").await, ["eruption"]);
    assert_eq!(search(&pool, "volc").await, ["eruption"]);
    assert!(search(&pool, "volcano engine").await.is_empty());
    assert!(search(&pool, "vo").await.is_empty());
    assert_eq!(search(&pool, "go").await, ["google"]);
}

#[sqlx::test(migrations = "../migrations")]
async fn finds_words_across_scripts_and_spellings(pool: PgPool) {
    let author = insert_author(&pool).await;
    for (article_slug, title) in [
        ("zurich", "Zürich"),
        ("street", "Straße"),
        ("athens", "Αθήνα"),
        ("moscow", "Москва"),
        ("tokyo", "東京都"),
        ("seoul", "서울특별시"),
        ("bangkok", "กรุงเทพมหานคร"),
        ("cairo", "القَاهِرة"),
        ("hindi", "हिन्दी"),
    ] {
        create(&pool, author, article_slug, &document(title, "Text.")).await;
    }

    for (query, expected) in [
        ("zurich", "zurich"),
        ("zu", "zurich"),
        ("ZU\u{308}RICH", "zurich"),
        ("STRASSE", "street"),
        ("αθηνα", "athens"),
        ("москв", "moscow"),
        ("京都", "tokyo"),
        ("都", "tokyo"),
        ("서울", "seoul"),
        ("เทพ", "bangkok"),
        ("القاهرة", "cairo"),
        ("हिन्दी", "hindi"),
    ] {
        assert_eq!(search(&pool, query).await, [expected], "{query}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn distinguishes_titles_by_accents_and_symbols(pool: PgPool) {
    let author = insert_author(&pool).await;
    for (article_slug, title) in [
        ("c", "C"),
        ("c-sharp", "C#"),
        ("c-plus-plus", "C++"),
        ("already", "Schon"),
        ("beautiful", "Schön"),
        ("exclamation", "!!!"),
    ] {
        create(&pool, author, article_slug, &document(title, "Text.")).await;
    }

    assert_eq!(search(&pool, "c++").await[0], "c-plus-plus");
    assert_eq!(search(&pool, "C#").await[0], "c-sharp");
    assert_eq!(search(&pool, "schön").await, ["beautiful", "already"]);
    assert_eq!(search(&pool, "schon").await, ["already", "beautiful"]);
    assert_eq!(search(&pool, "!!!").await, ["exclamation"]);
    assert!(search(&pool, "???").await.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn indexes_semantic_text_only(pool: PgPool) {
    let author = insert_author(&pool).await;
    let mut builder = DocumentBuilder::new("Title");
    let nested = builder.add(paragraph("nestedword"));
    let inner = builder.add(json!({
        "type": "group",
        "children": [nested],
        "layouts": { "wide": { "mode": "auto", "direction": "row", "gap": 8, "padding": 0, "align": "start" } }
    }));
    let shape = builder.add(json!({ "type": "shape", "shape": "ellipse", "fill": "#336699" }));
    builder.push(json!({ "type": "group", "children": [inner, shape] }));
    builder.push(json!({
        "type": "facts",
        "entries": [{ "id": new_id(), "label": text("labelword"), "value": text("valueword") }]
    }));
    builder.push(json!({
        "type": "text",
        "blocks": [{
            "type": "list",
            "id": new_id(),
            "ordered": true,
            "items": [{ "id": new_id(), "content": text("itemword") }]
        }]
    }));
    create(&pool, author, "nested", &builder.build()).await;

    for query in ["nestedword", "labelword", "valueword", "itemword"] {
        assert_eq!(search(&pool, query).await, ["nested"], "{query}");
    }
    for query in [
        "group",
        "ellipse",
        "336699",
        "wide",
        "auto",
        "row",
        "paragraph",
        "ordered",
    ] {
        assert!(search(&pool, query).await.is_empty(), "{query}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn searches_the_current_revision_only(pool: PgPool) {
    let author = insert_author(&pool).await;
    let first = create(&pool, author, "stone", &document("Marble", "oldword")).await;
    let second = publish(&pool, author, &first, &document("Granite", "newword"))
        .await
        .unwrap();

    assert!(search(&pool, "marble").await.is_empty());
    assert!(search(&pool, "oldword").await.is_empty());
    assert_eq!(search(&pool, "granite").await, ["stone"]);
    assert_eq!(search(&pool, "newword").await, ["stone"]);

    let conflict = publish(&pool, author, &first, &document("Slate", "lostword")).await;
    assert!(matches!(
        conflict,
        Err(PublishRevisionError::Conflict { .. })
    ));
    assert!(search(&pool, "lostword").await.is_empty());
    assert_eq!(
        entry_revision(&pool, first.article_id).await,
        Some(second.revision_id)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn finds_drafts_only_after_publishing(pool: PgPool) {
    let author = insert_author(&pool).await;
    let limits = DraftLimits::from(&DraftConfig::default());
    let published = create(&pool, author, "granite", &document("Granite", "publicword")).await;

    let new_article = create_draft(
        &pool,
        author,
        DraftTarget::NewArticle {
            slug: Some(slug("secret")),
        },
        serde_json::to_value(document("Secret", "secretword")).unwrap(),
        &limits,
    )
    .await
    .unwrap();
    let edit = create_draft(
        &pool,
        author,
        DraftTarget::Article {
            article_id: published.article_id,
            base_revision_id: published.revision_id,
        },
        serde_json::to_value(document("Granite", "publicword")).unwrap(),
        &limits,
    )
    .await
    .unwrap();
    let edit = save_draft(
        &pool,
        author,
        edit.metadata.id,
        edit.metadata.version,
        serde_json::to_value(document("Granite", "editedword")).unwrap(),
        DraftChanges::default(),
        &limits,
    )
    .await
    .unwrap();

    assert!(search(&pool, "secretword").await.is_empty());
    assert!(search(&pool, "editedword").await.is_empty());

    for draft in [&new_article.metadata, &edit.metadata] {
        publish_draft(
            &pool,
            author,
            draft.id,
            draft.version,
            &summary(),
            &unlimited(),
        )
        .await
        .unwrap();
    }

    assert_eq!(search(&pool, "secretword").await, ["secret"]);
    assert_eq!(search(&pool, "editedword").await, ["granite"]);
    assert!(search(&pool, "publicword").await.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_publishes_leave_the_index_at_the_head(pool: PgPool) {
    let author = insert_author(&pool).await;
    let mut head = create(&pool, author, "stone", &document("Stone", "start")).await;

    for round in 0..5 {
        let first = document("Stone", &format!("left{round}"));
        let second = document("Stone", &format!("right{round}"));
        let (first, second, indexed) = tokio::join!(
            publish(&pool, author, &head, &first),
            publish(&pool, author, &head, &second),
            index_outdated_articles(&pool),
        );
        indexed.unwrap();
        let (winner, word) = match (first, second) {
            (Ok(winner), Err(PublishRevisionError::Conflict { .. })) => (winner, "left"),
            (Err(PublishRevisionError::Conflict { .. }), Ok(winner)) => (winner, "right"),
            other => panic!("exactly one publish must succeed: {other:?}"),
        };
        assert_eq!(
            entry_revision(&pool, head.article_id).await,
            Some(winner.revision_id)
        );
        assert_eq!(search(&pool, word).await, ["stone"]);
        head = winner;
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn pages_are_complete_and_stable_while_articles_are_added(pool: PgPool) {
    let author = insert_author(&pool).await;
    let mut expected = HashSet::new();
    for number in 0..23 {
        let title = if number % 3 == 0 {
            format!("Granite {number}")
        } else {
            format!("Article {number}")
        };
        let article_slug = format!("article-{number}");
        create(&pool, author, &article_slug, &document(&title, "granite")).await;
        expected.insert(article_slug);
    }
    let all_at_once = search(&pool, "granite").await;

    let mut paged = Vec::new();
    let mut cursor = None;
    loop {
        let page = search_page(&pool, "granite", cursor, "5").await;
        assert!(page.articles.len() <= 5);
        paged.extend(page.articles.into_iter().map(|article| article.slug));
        let Some(next) = page.next_cursor else { break };
        cursor = Some(SearchCursor::parse(&next.to_string()).unwrap());
        let added = format!("added-{}", paged.len());
        create(
            &pool,
            author,
            &added,
            &document("Granite granite", "granite"),
        )
        .await;
    }

    let original: Vec<String> = paged
        .iter()
        .filter(|article_slug| expected.contains(*article_slug))
        .cloned()
        .collect();
    assert_eq!(original, all_at_once);
    assert_eq!(paged.iter().collect::<HashSet<_>>().len(), paged.len());
}

async fn change_head_without_indexing(
    connection: &mut PgConnection,
    article: &PublishedRevision,
    author: IdentityId,
    document: &Value,
) {
    let revision = RevisionId::generate();
    sqlx::query(
        "INSERT INTO article_revisions
             (id, article_id, parent_revision_id, author_identity_id, summary, schema_version,
              document)
         VALUES ($1, $2, $3, $4, '', 1, $5)",
    )
    .bind(revision)
    .bind(article.article_id)
    .bind(article.revision_id)
    .bind(author)
    .bind(document)
    .execute(&mut *connection)
    .await
    .unwrap();
    sqlx::query("UPDATE articles SET head_revision_id = $1 WHERE id = $2")
        .bind(revision)
        .bind(article.article_id)
        .execute(&mut *connection)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn hides_outdated_entries_until_they_are_indexed_again(pool: PgPool) {
    let author = insert_author(&pool).await;
    let article = create(&pool, author, "stone", &document("Stone", "oldword")).await;
    let changed = serde_json::to_value(document("Stone", "newword")).unwrap();
    let mut connection = pool.acquire().await.unwrap();
    change_head_without_indexing(&mut connection, &article, author, &changed).await;

    assert!(search(&pool, "stone").await.is_empty());
    assert!(search(&pool, "oldword").await.is_empty());

    let first = index_outdated_articles(&pool).await.unwrap();
    let second = index_outdated_articles(&pool).await.unwrap();

    assert_eq!(
        first,
        IndexingSummary {
            indexed: 1,
            unreadable: 0
        }
    );
    assert_eq!(second, IndexingSummary::default());
    assert_eq!(search(&pool, "newword").await, ["stone"]);
    assert!(search(&pool, "oldword").await.is_empty());
}

async fn wait_for_blocked_query(pool: &PgPool) {
    for _ in 0..200 {
        let blocked: bool = sqlx::query_scalar(
            "SELECT EXISTS (
                 SELECT FROM pg_stat_activity
                 WHERE datname = current_database() AND wait_event_type = 'Lock'
             )",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if blocked {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("no query waits for a lock");
}

#[sqlx::test(migrations = "../migrations")]
async fn indexing_waits_for_a_running_publication(pool: PgPool) {
    let author = insert_author(&pool).await;
    let article = create(&pool, author, "stone", &document("Stone", "firstword")).await;
    let second = serde_json::to_value(document("Stone", "secondword")).unwrap();
    let third = serde_json::to_value(document("Stone", "thirdword")).unwrap();
    let mut connection = pool.acquire().await.unwrap();
    change_head_without_indexing(&mut connection, &article, author, &second).await;

    let mut publication = pool.begin().await.unwrap();
    change_head_without_indexing(&mut publication, &article, author, &third).await;
    let indexing = tokio::spawn({
        let pool = pool.clone();
        async move { index_outdated_articles(&pool).await }
    });
    wait_for_blocked_query(&pool).await;
    publication.commit().await.unwrap();
    indexing.await.unwrap().unwrap();

    assert_eq!(search(&pool, "thirdword").await, ["stone"]);
    assert!(search(&pool, "secondword").await.is_empty());
}

#[derive(Debug)]
struct MigrationsBefore(i64);

impl MigrationSource<'static> for MigrationsBefore {
    fn resolve(
        self,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<Migration>, BoxDynError>> + Send + 'static>> {
        Box::pin(async move {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../migrations");
            let migrator = Migrator::new(path).await?;
            Ok(migrator
                .iter()
                .filter(|migration| migration.version < self.0)
                .cloned()
                .collect())
        })
    }
}

async fn insert_article_before_search(
    pool: &PgPool,
    author: IdentityId,
    article_slug: &str,
    document: &Value,
) {
    let article = ArticleId::generate();
    let revision = RevisionId::generate();
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO articles (id, slug, title, head_revision_id) VALUES ($1, $2, $2, $3)")
        .bind(article)
        .bind(article_slug)
        .bind(revision)
        .execute(&mut *transaction)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO article_revisions
             (id, article_id, author_identity_id, summary, schema_version, document)
         VALUES ($1, $2, $3, '', 1, $4)",
    )
    .bind(revision)
    .bind(article)
    .bind(author)
    .bind(document)
    .execute(&mut *transaction)
    .await
    .unwrap();
    transaction.commit().await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn indexes_existing_articles_after_the_migration(pool: PgPool) {
    Migrator::new(MigrationsBefore(SEARCH_MIGRATION))
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    let author = insert_author(&pool).await;
    let granite = document("Granite", "An igneous rock with a coarse texture.");
    insert_article_before_search(
        &pool,
        author,
        "granite",
        &serde_json::to_value(&granite).unwrap(),
    )
    .await;
    insert_article_before_search(
        &pool,
        author,
        "broken",
        &json!({ "schema": 99, "text": "igneous" }),
    )
    .await;
    insert_article_before_search(
        &pool,
        author,
        "basalt",
        &serde_json::to_value(document("Basalt", "Another igneous rock.")).unwrap(),
    )
    .await;

    Migrator::new(Path::new("../migrations"))
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    let summary = index_outdated_articles(&pool).await.unwrap();

    assert_eq!(
        summary,
        IndexingSummary {
            indexed: 2,
            unreadable: 1
        }
    );
    let found: HashSet<String> = search(&pool, "igneous").await.into_iter().collect();
    assert_eq!(
        found,
        HashSet::from(["granite".to_owned(), "basalt".to_owned()])
    );

    create(&pool, author, "published", &granite).await;
    let distinct_entries: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM (
             SELECT DISTINCT title_text, title_key, title_lexemes::text, lexemes::text, body_text
             FROM article_search_entries
             WHERE title_key = 'granite'
         ) AS entries",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(distinct_entries, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_articles_with_extreme_vocabulary_and_titles(pool: PgPool) {
    let author = insert_author(&pool).await;
    let words: Vec<String> = (0..250_000).map(|number| format!("w{number:x}")).collect();
    let mut builder = DocumentBuilder::new(&"ﷺ".repeat(300));
    for chunk in words.chunks(10_000) {
        builder.push(paragraph(&chunk.join(" ")));
    }
    create(&pool, author, "extreme", &builder.build()).await;

    assert_eq!(search(&pool, "w0 w1 w2").await, ["extreme"]);

    let longest = "長".repeat(300);
    create(&pool, author, "long-title", &document(&longest, "Text.")).await;
    assert_eq!(
        search(&pool, &"長".repeat(200)).await,
        ["long-title"],
        "long titles stay searchable"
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
async fn serves_results_anonymously_with_cache_headers(pool: PgPool) {
    let author = insert_author(&pool).await;
    let granite = create(
        &pool,
        author,
        "granite",
        &document("Granite", "Granite is <b>coarse</b>."),
    )
    .await;
    let updated_at: String = sqlx::query_scalar(
        "SELECT to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         FROM articles",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let router = router(pool);

    let response = get(&router, "/api/v1/search?q=+granite+", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.body,
        json!({
            "articles": [{
                "id": granite.article_id.as_uuid(),
                "slug": "granite",
                "title": "Granite",
                "updated_at": updated_at,
                "excerpt": [
                    { "text": "Granite", "match": true },
                    { "text": " is <b>coarse</b>.", "match": false }
                ]
            }],
            "next_cursor": null
        })
    );
    assert_eq!(response.headers[CACHE_CONTROL], "public, max-age=60");
    assert!(!response.headers.contains_key(SET_COOKIE));

    let tag = response.headers[ETAG].to_str().unwrap();
    let unchanged = get(&router, "/api/v1/search?q=granite", Some(tag)).await;
    assert_eq!(unchanged.status, StatusCode::NOT_MODIFIED);

    let empty = get(&router, "/api/v1/search?q=basalt", None).await;
    assert_eq!(empty.status, StatusCode::OK);
    assert_eq!(empty.body, json!({ "articles": [], "next_cursor": null }));
}

#[sqlx::test(migrations = "../migrations")]
async fn pages_through_results_with_the_returned_cursor(pool: PgPool) {
    let author = insert_author(&pool).await;
    for number in 0..3 {
        create(
            &pool,
            author,
            &format!("article-{number}"),
            &document("Granite", "Text."),
        )
        .await;
    }
    let router = router(pool);

    let first = get(&router, "/api/v1/search?q=granite&limit=2", None).await;
    let cursor = first.body["next_cursor"].as_str().unwrap();
    let second = get(
        &router,
        &format!("/api/v1/search?q=granite&limit=2&cursor={cursor}"),
        None,
    )
    .await;

    assert_eq!(first.body["articles"].as_array().unwrap().len(), 2);
    assert_eq!(second.body["articles"][0]["slug"], "article-2");
    assert_eq!(second.body["next_cursor"], Value::Null);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_parameters_with_stable_codes(pool: PgPool) {
    let router = router(pool);
    let too_long = format!("/api/v1/search?q={}", "a".repeat(201));

    for (path, code) in [
        ("/api/v1/search", "invalid_search"),
        ("/api/v1/search?q=", "invalid_search"),
        ("/api/v1/search?q=%20%00", "invalid_search"),
        (too_long.as_str(), "invalid_search"),
        ("/api/v1/search?q=a&q=b", "invalid_query"),
        ("/api/v1/search?q=a&limit=0", "invalid_limit"),
        ("/api/v1/search?q=a&limit=51", "invalid_limit"),
        ("/api/v1/search?q=a&cursor=1", "invalid_cursor"),
    ] {
        let response = get(&router, path, None).await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{path}");
        assert_eq!(response.body["error"]["code"], code, "{path}");
    }

    for query in [
        "%27%20%7C%20%21%3A%2A",
        "%5C%27",
        "a%00b",
        "%EF%BF%BD",
        "()",
    ] {
        let response = get(&router, &format!("/api/v1/search?q={query}"), None).await;
        assert_eq!(response.status, StatusCode::OK, "{query}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn gives_up_on_slow_searches(pool: PgPool) {
    let router = router(pool.clone());
    let mut blocker = pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE article_search_entries IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await
        .unwrap();

    let response = tokio::time::timeout(
        Duration::from_secs(20),
        get(&router, "/api/v1/search?q=granite", None),
    )
    .await
    .unwrap();

    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.body["error"]["code"], "service_busy");
    assert_eq!(response.headers[RETRY_AFTER], "1");
}

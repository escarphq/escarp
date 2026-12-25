// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "common/migrations.rs"]
mod migrations;
#[path = "common/undetermined_articles.rs"]
mod undetermined_articles;

use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    fmt::Debug,
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    Router,
    body::Body,
    http::{
        HeaderMap, Request, StatusCode,
        header::{CACHE_CONTROL, ETAG, IF_NONE_MATCH, RETRY_AFTER, SET_COOKIE},
    },
};
use http_body_util::BodyExt;
use migrations::{apply_all_migrations, apply_migrations_before};
use opensearch::{
    OpenSearch,
    http::{Method, StatusCode as EngineStatus, headers::HeaderMap as EngineHeaders},
};
use rhemon_api::articles::RedactionGeneration;
use rhemon_api::licences::LicenceReference;
use rhemon_api::{
    accounts::IdentityId,
    app::build_router,
    articles::{
        ArticleId, ArticleLookup, ArticleSearch, ArticleSearchPage, ArticleSlug, ArticleTitle,
        PublishRevisionError, PublishedRevision, PublishingLimits, RevisionId, RevisionSummary,
        SearchArticlesError, SearchCursor, SearchEngineError, SearchIndexingError, SearchPageSize,
        SearchState, TextKind, change_article_language, index_changed_articles,
        maintain_search_index, publish_revision, rebuild_search_index, search_articles,
    },
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, DraftConfig, EmailVerificationConfig, OpenSearchConfig, RegistrationConfig,
        SearchConfig, SessionConfig,
    },
    content_language::{ContentLanguage, ContentLanguageFilter},
    drafts::{DraftChanges, DraftLimits, DraftTarget, create_draft, publish_draft, save_draft},
    state::AppState,
};
use rhemon_core::document::Document;
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::watch,
};
use tower::ServiceExt;
use undetermined_articles::insert_undetermined_article;
use url::Url;
use uuid::Uuid;

const SEARCH_MIGRATION: i64 = 20_261_219_110_000;

struct DocumentBuilder {
    nodes: serde_json::Map<String, Value>,
    children: Vec<Value>,
}

fn draft_reads() -> &'static rhemon_api::document_reads::DocumentReads {
    static READS: std::sync::LazyLock<rhemon_api::document_reads::DocumentReads> =
        std::sync::LazyLock::new(rhemon_api::document_reads::DocumentReads::default);
    &READS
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
    insert_account(pool, "jane").await
}

async fn insert_account(pool: &PgPool, username: &str) -> IdentityId {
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
    document: &Document,
) -> PublishedRevision {
    let title = ArticleTitle::from_document(document).unwrap();
    let article_id = ArticleId::generate();
    let revision_id = insert_undetermined_article(
        pool,
        article_id.as_uuid(),
        author,
        article_slug,
        title.as_str(),
        &serde_json::to_value(document).unwrap(),
    )
    .await;
    PublishedRevision {
        article_id,
        revision_id: RevisionId::from(revision_id),
        parent_id: None,
        title,
    }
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
        Some(&LicenceReference::current()),
    )
    .await
}

async fn change_language(
    pool: &PgPool,
    actor: IdentityId,
    article: &PublishedRevision,
    expected: &str,
    language: &str,
) {
    change_article_language(
        pool,
        &ArticleLookup::Id(article.article_id),
        ContentLanguage::parse(expected).unwrap(),
        ContentLanguage::parse(language).unwrap(),
        None,
        actor,
    )
    .await
    .unwrap();
}

fn engine_url() -> Url {
    std::env::var("RHEMON_OPENSEARCH_URL")
        .expect("RHEMON_OPENSEARCH_URL must be set to run the search tests")
        .parse()
        .unwrap()
}

const BUSY_RETRIES: BusyRetries = BusyRetries {
    attempts: 4,
    first_delay: Duration::from_millis(500),
    time_limit: Duration::from_secs(60),
};

trait OverloadError: Debug {
    fn is_overload(&self) -> bool;
}

impl OverloadError for SearchIndexingError {
    fn is_overload(&self) -> bool {
        matches!(self, Self::Engine(SearchEngineError::Busy))
    }
}

impl OverloadError for SearchArticlesError {
    fn is_overload(&self) -> bool {
        matches!(self, Self::Busy)
    }
}

struct BusyRetries {
    attempts: u32,
    first_delay: Duration,
    time_limit: Duration,
}

impl BusyRetries {
    async fn run<T, E: OverloadError>(
        &self,
        step: &str,
        operation: impl AsyncFn() -> Result<T, E>,
    ) -> T {
        tokio::time::timeout(self.time_limit, self.repeat(step, operation))
            .await
            .unwrap_or_else(|_| {
                panic!(
                    "{step} did not finish within {:?}, including retries while OpenSearch was \
                     overloaded or too slow",
                    self.time_limit
                )
            })
    }

    async fn repeat<T, E: OverloadError>(
        &self,
        step: &str,
        operation: impl AsyncFn() -> Result<T, E>,
    ) -> T {
        let mut attempt = 1;
        let mut delay = self.first_delay;
        loop {
            match operation().await {
                Ok(value) => return value,
                Err(error) if error.is_overload() => {
                    assert!(
                        attempt < self.attempts,
                        "{step} failed: OpenSearch was still overloaded or too slow at attempt \
                         {attempt}"
                    );
                }
                Err(error) => panic!("{step} failed: {error:?}"),
            }
            tokio::time::sleep(delay).await;
            attempt += 1;
            delay *= 2;
        }
    }
}

struct Engine {
    pool: PgPool,
    state: Arc<SearchState>,
    client: OpenSearch,
    index_prefix: String,
}

impl Engine {
    fn new(pool: &PgPool) -> Self {
        let index_prefix = format!("test-{}", Uuid::now_v7().simple());
        Self {
            pool: pool.clone(),
            state: connect(&engine_url(), &index_prefix),
            client: OpenSearch::new(
                opensearch::http::transport::Transport::single_node(engine_url().as_str()).unwrap(),
            ),
            index_prefix,
        }
    }

    async fn build_index(&self) {
        while BUSY_RETRIES
            .run("maintaining the search index", async || {
                maintain_search_index(&self.pool, &self.state).await
            })
            .await
        {}
    }

    async fn index_changes(&self) {
        while BUSY_RETRIES
            .run("indexing changed articles", async || {
                index_changed_articles(&self.pool, &self.state).await
            })
            .await
        {}
    }

    async fn settle(&self) {
        self.build_index().await;
        self.index_changes().await;
        self.build_index().await;
    }

    async fn search_page(
        &self,
        query: &str,
        after: Option<SearchCursor>,
        limit: &str,
    ) -> Result<ArticleSearchPage, SearchArticlesError> {
        search_articles(
            &self.pool,
            &self.state,
            &ArticleSearch::parse(query).unwrap(),
            after,
            SearchPageSize::parse(Some(limit)).unwrap(),
        )
        .await
    }

    async fn search(&self, query: &str) -> Vec<String> {
        let page = BUSY_RETRIES
            .run(&format!("searching for {query:?}"), async || {
                self.search_page(query, None, "50").await
            })
            .await;
        page.articles
            .into_iter()
            .map(|article| article.slug)
            .collect()
    }

    async fn refresh(&self) {
        let path = format!("{}-*/_refresh", self.index_prefix);
        let (status, _) = self.send(Method::Post, &path, None).await;
        assert_eq!(status.as_u16(), 200);
    }

    async fn search_in(&self, language: &str, query: &str) -> Vec<String> {
        let language = ContentLanguageFilter::parse(language).unwrap();
        let mut found = Vec::new();
        let mut after = None;
        loop {
            let page = BUSY_RETRIES
                .run(&format!("searching for {query:?}"), async || {
                    search_articles(
                        &self.pool,
                        &self.state,
                        &ArticleSearch::parse(query)
                            .unwrap()
                            .in_language(Some(language.clone())),
                        after,
                        SearchPageSize::parse(Some("2")).unwrap(),
                    )
                    .await
                })
                .await;
            found.extend(page.articles.into_iter().map(|article| article.slug));
            after = page.next_cursor;
            if after.is_none() {
                return found;
            }
        }
    }

    async fn send(&self, method: Method, path: &str, body: Option<Value>) -> (EngineStatus, Value) {
        let response = self
            .client
            .send(
                method,
                path,
                EngineHeaders::new(),
                None::<&()>,
                body.map(opensearch::http::request::JsonBody::new),
                None,
            )
            .await
            .unwrap();
        let status = response.status_code();
        (status, response.json().await.unwrap_or(Value::Null))
    }

    async fn use_previous_structure(&self) -> String {
        self.settle().await;
        let current = index_names(&self.pool, "active").await.remove(0);
        let (_, mut definitions) = self.send(Method::Get, &current, None).await;
        let mut definition = definitions[&current].take();
        let previous = format!(
            "{}-articles-v1-{}",
            self.index_prefix,
            Uuid::now_v7().simple()
        );
        definition["aliases"] = json!({ format!("{previous}-write"): {} });
        definition["mappings"]["properties"]
            .as_object_mut()
            .unwrap()
            .remove("language")
            .unwrap();
        let settings = definition["settings"]["index"].as_object_mut().unwrap();
        settings.retain(|name, _| {
            !["creation_date", "provided_name", "uuid", "version"].contains(&name.as_str())
        });
        let (status, body) = self.send(Method::Put, &previous, Some(definition)).await;
        assert_eq!(status.as_u16(), 200, "{body}");
        self.send(Method::Delete, &current, None).await;
        sqlx::query(
            "UPDATE article_search_indexes
             SET name = $1, structure = 'opensearch-1', indexed_version = 0",
        )
        .bind(&previous)
        .execute(&self.pool)
        .await
        .unwrap();
        sqlx::query("UPDATE articles SET search_version = 0")
            .execute(&self.pool)
            .await
            .unwrap();
        self.index_changes().await;
        self.refresh().await;
        previous
    }

    async fn lose_articles(&self, index: &str) {
        let articles: Vec<(Uuid, i64)> = sqlx::query_as("SELECT id, search_version FROM articles")
            .fetch_all(&self.pool)
            .await
            .unwrap();
        for (article, version) in articles {
            let path =
                format!("{index}/_doc/{article}?version={version}&version_type=external_gte");
            let (status, _) = self.send(Method::Delete, &path, None).await;
            assert_eq!(status.as_u16(), 200);
        }
    }

    async fn store_lost_revision(&self, index: &str, article: &PublishedRevision, version: i64) {
        let article = article.article_id.as_uuid();
        let path = format!("{index}/_doc/{article}?version={version}&version_type=external");
        let source = json!({
            "article_id": article,
            "search_version": version,
            "language": "und",
            "title_text": "stone",
            "title_key": "stone",
            "title_terms": "stone",
            "heading_terms": "",
            "body_terms": "lostword",
            "alternative_terms": "",
            "body_text": "lostword"
        });
        let (status, body) = self.send(Method::Put, &path, Some(source)).await;
        assert!(status.is_success(), "{body}");
    }

    async fn exists(&self, index: &str) -> bool {
        let (status, _) = self.send(Method::Get, index, None).await;
        status.as_u16() == 200
    }

    async fn clean_up(self) {
        self.send(Method::Delete, &format!("{}-*", self.index_prefix), None)
            .await;
    }
}

fn connect(url: &Url, index_prefix: &str) -> Arc<SearchState> {
    let config = SearchConfig::OpenSearch(OpenSearchConfig {
        url: url.clone(),
        credentials: None,
        ca_certificate: None,
        index_prefix: index_prefix.to_owned(),
    });
    Arc::new(SearchState::new(&config).unwrap())
}

const OVERLOADED_RESPONSE: &[u8] =
    b"HTTP/1.1 429 Too Many Requests\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Connection {
    Forwarding,
    Held,
    HoldingUpdates,
    LosingResponses,
    Overloaded,
    Refused,
}

impl Connection {
    fn holds(self, request: &[u8]) -> bool {
        match self {
            Self::Held => true,
            Self::HoldingUpdates => request.starts_with(b"PUT "),
            _ => false,
        }
    }
}

struct UnreliableConnection {
    url: Url,
    mode: watch::Sender<Connection>,
    held: watch::Receiver<u32>,
}

impl UnreliableConnection {
    async fn open() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
        let (mode, modes) = watch::channel(Connection::Forwarding);
        let (held_count, held) = watch::channel(0);
        tokio::spawn(async move {
            loop {
                let (client, _) = listener.accept().await.unwrap();
                tokio::spawn(forward(client, modes.clone(), held_count.clone()));
            }
        });
        Self { url, mode, held }
    }

    fn set(&self, mode: Connection) {
        self.mode.send(mode).unwrap();
    }

    async fn wait_until_held(&mut self) {
        tokio::time::timeout(
            Duration::from_secs(20),
            self.held.wait_for(|held| *held > 0),
        )
        .await
        .unwrap()
        .unwrap();
    }

    async fn end_overload(&mut self) {
        self.wait_until_held().await;
        self.set(Connection::Forwarding);
    }
}

async fn forward(
    mut client: TcpStream,
    mut modes: watch::Receiver<Connection>,
    held: watch::Sender<u32>,
) {
    let target = engine_url();
    let address = (
        target.host_str().unwrap().to_owned(),
        target.port_or_known_default().unwrap(),
    );
    let mut server = TcpStream::connect(address).await.unwrap();
    let mut request = vec![0; 64 * 1024];
    let mut response = vec![0; 64 * 1024];
    loop {
        if *modes.borrow_and_update() == Connection::Refused {
            return;
        }
        tokio::select! {
            _ = modes.changed() => {}
            read = client.read(&mut request) => {
                let Ok(length @ 1..) = read else { return };
                if *modes.borrow() == Connection::Overloaded {
                    client.write_all(OVERLOADED_RESPONSE).await.unwrap();
                    held.send_modify(|held| *held += 1);
                    return;
                }
                if modes.borrow().holds(&request[..length]) {
                    held.send_modify(|held| *held += 1);
                    modes
                        .wait_for(|mode| !mode.holds(&request[..length]))
                        .await
                        .unwrap();
                }
                server.write_all(&request[..length]).await.unwrap();
            }
            read = server.read(&mut response) => {
                let Ok(length @ 1..) = read else { return };
                if *modes.borrow() == Connection::LosingResponses {
                    return;
                }
                if client.write_all(&response[..length]).await.is_err() {
                    return;
                }
            }
        }
    }
}

async fn outbox_size(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM article_search_outbox")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn index_names(pool: &PgPool, state: &str) -> Vec<String> {
    sqlx::query_scalar("SELECT name FROM article_search_indexes WHERE state = $1 ORDER BY name")
        .bind(state)
        .fetch_all(pool)
        .await
        .unwrap()
}

fn fast_retries() -> BusyRetries {
    BusyRetries {
        first_delay: Duration::from_millis(10),
        ..BUSY_RETRIES
    }
}

fn busy<T>() -> Result<T, SearchIndexingError> {
    Err(SearchEngineError::Busy.into())
}

#[tokio::test]
async fn busy_retries_wait_longer_after_every_attempt() {
    let starts = RefCell::new(Vec::new());
    let value = fast_retries()
        .run("a step", async || {
            starts.borrow_mut().push(Instant::now());
            if starts.borrow().len() < 4 {
                busy()
            } else {
                Ok("done")
            }
        })
        .await;

    assert_eq!(value, "done");
    let starts = starts.into_inner();
    for (pair, delay) in starts.windows(2).zip([10, 20, 40]) {
        assert!(pair[1] - pair[0] >= Duration::from_millis(delay));
    }
}

#[tokio::test]
#[should_panic(
    expected = "a step failed: OpenSearch was still overloaded or too slow at attempt 4"
)]
async fn busy_retries_give_up_after_the_last_attempt() {
    fast_retries().run("a step", async || busy::<()>()).await;
}

#[tokio::test]
#[should_panic(expected = "a step failed: Engine(Blocked)")]
async fn busy_retries_do_not_repeat_other_errors() {
    let attempts = Cell::new(0);
    fast_retries()
        .run("a step", async || {
            attempts.set(attempts.get() + 1);
            if attempts.get() == 1 {
                Err(SearchIndexingError::from(SearchEngineError::Blocked))
            } else {
                Ok(())
            }
        })
        .await;
}

#[tokio::test]
#[should_panic(
    expected = "a search failed: OpenSearch was still overloaded or too slow at attempt 4"
)]
async fn busy_searches_give_up_after_the_last_attempt() {
    fast_retries()
        .run("a search", async || Err::<(), _>(SearchArticlesError::Busy))
        .await;
}

#[tokio::test]
#[should_panic(expected = "a search failed: Outdated")]
async fn failed_searches_are_not_repeated() {
    let attempts = Cell::new(0);
    fast_retries()
        .run("a search", async || {
            attempts.set(attempts.get() + 1);
            if attempts.get() == 1 {
                Err(SearchArticlesError::Outdated)
            } else {
                Ok(())
            }
        })
        .await;
}

#[tokio::test]
#[should_panic(expected = "a step did not finish within 20ms, including retries")]
async fn busy_retries_are_limited_in_time() {
    let retries = BusyRetries {
        first_delay: Duration::from_secs(60),
        time_limit: Duration::from_millis(20),
        ..BUSY_RETRIES
    };
    retries.run("a step", async || busy::<()>()).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn test_engines_continue_after_an_overload(pool: PgPool) {
    let mut engine = Engine::new(&pool);
    let author = insert_author(&pool).await;

    let mut connection = UnreliableConnection::open().await;
    connection.set(Connection::Overloaded);
    engine.state = connect(&connection.url, &engine.index_prefix);
    tokio::join!(engine.build_index(), connection.end_overload());
    assert_eq!(index_names(&pool, "active").await.len(), 1);

    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    let mut connection = UnreliableConnection::open().await;
    connection.set(Connection::Overloaded);
    engine.state = connect(&connection.url, &engine.index_prefix);
    tokio::join!(engine.index_changes(), connection.end_overload());
    assert_eq!(outbox_size(&pool).await, 0);

    for language in [None, Some("und")] {
        let mut connection = UnreliableConnection::open().await;
        engine.state = connect(&connection.url, &engine.index_prefix);
        engine.settle().await;
        connection.set(Connection::Overloaded);
        let search = async {
            match language {
                Some(language) => engine.search_in(language, "stone").await,
                None => engine.search("stone").await,
            }
        };
        let (found, ()) = tokio::join!(search, connection.end_overload());
        assert_eq!(found, ["stone"]);
    }
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn prefers_exact_titles_then_title_matches(pool: PgPool) {
    let engine = Engine::new(&pool);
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

    engine.settle().await;
    let found = engine.search("GRANITE").await;

    assert_eq!(found[..3], ["exact", "punctuated", "start"]);
    assert_eq!(
        found[3..5].iter().collect::<HashSet<_>>(),
        ["inner".to_owned(), "longer-word".to_owned()]
            .iter()
            .collect()
    );
    assert_eq!(found[5..], ["body"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn ranks_headings_above_body_text(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let in_body = DocumentBuilder::new("First")
        .section("History", "About erosion here.")
        .build();
    let in_heading = DocumentBuilder::new("Second")
        .section("Erosion", "About history here.")
        .build();
    create(&pool, author, "body", &in_body).await;
    create(&pool, author, "heading", &in_heading).await;

    engine.settle().await;
    assert_eq!(engine.search("erosion").await, ["heading", "body"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_every_word_and_matches_prefixes(pool: PgPool) {
    let engine = Engine::new(&pool);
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

    engine.settle().await;
    assert_eq!(engine.search("volcano ash").await, ["eruption"]);
    assert_eq!(engine.search("volc").await, ["eruption"]);
    assert!(engine.search("volcano engine").await.is_empty());
    assert!(engine.search("vo").await.is_empty());
    assert_eq!(engine.search("go").await, ["google"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn finds_words_across_scripts_and_spellings(pool: PgPool) {
    let engine = Engine::new(&pool);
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

    engine.settle().await;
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
        assert_eq!(engine.search(query).await, [expected], "{query}");
    }
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn distinguishes_titles_by_accents_and_symbols(pool: PgPool) {
    let engine = Engine::new(&pool);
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

    engine.settle().await;
    assert_eq!(engine.search("c++").await[0], "c-plus-plus");
    assert_eq!(engine.search("C#").await[0], "c-sharp");
    assert_eq!(engine.search("schön").await, ["beautiful", "already"]);
    assert_eq!(engine.search("schon").await, ["already", "beautiful"]);
    assert_eq!(engine.search("!!!").await, ["exclamation"]);
    assert!(engine.search("???").await.is_empty());
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn indexes_semantic_text_only(pool: PgPool) {
    let engine = Engine::new(&pool);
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

    engine.settle().await;
    for query in ["nestedword", "labelword", "valueword", "itemword"] {
        assert_eq!(engine.search(query).await, ["nested"], "{query}");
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
        assert!(engine.search(query).await.is_empty(), "{query}");
    }
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn searches_the_current_revision_only(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let first = create(&pool, author, "stone", &document("Marble", "oldword")).await;
    publish(&pool, author, &first, &document("Granite", "newword"))
        .await
        .unwrap();

    engine.settle().await;
    assert!(engine.search("marble").await.is_empty());
    assert!(engine.search("oldword").await.is_empty());
    assert_eq!(engine.search("granite").await, ["stone"]);
    assert_eq!(engine.search("newword").await, ["stone"]);

    let conflict = publish(&pool, author, &first, &document("Slate", "lostword")).await;
    assert!(matches!(
        conflict,
        Err(PublishRevisionError::Conflict { .. })
    ));
    engine.settle().await;
    assert!(engine.search("lostword").await.is_empty());
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn finds_drafts_only_after_publishing(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let limits = DraftLimits::from(&DraftConfig::default());
    let published = create(&pool, author, "granite", &document("Granite", "publicword")).await;

    let new_article = create_draft(
        &pool,
        author,
        DraftTarget::NewArticle {
            slug: Some(slug("secret")),
            language: ContentLanguage::parse("en").unwrap(),
            text_kind: TextKind::Article,
        },
        serde_json::to_value(document("Secret", "secretword")).unwrap(),
        RedactionGeneration::default(),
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
        RedactionGeneration::default(),
        &limits,
    )
    .await
    .unwrap();
    let edit = save_draft(
        &pool,
        draft_reads(),
        author,
        edit.metadata.id,
        edit.metadata.version,
        serde_json::to_value(document("Granite", "editedword")).unwrap(),
        DraftChanges::default(),
        RedactionGeneration::default(),
        &limits,
    )
    .await
    .unwrap();

    engine.settle().await;
    assert!(engine.search("secretword").await.is_empty());
    assert!(engine.search("editedword").await.is_empty());

    for draft in [&new_article.metadata, &edit.metadata] {
        publish_draft(
            &pool,
            draft_reads(),
            author,
            draft.id,
            draft.version,
            &summary(),
            &unlimited(),
            Some(&LicenceReference::current()),
        )
        .await
        .unwrap();
    }

    engine.settle().await;
    assert_eq!(engine.search("secretword").await, ["secret"]);
    assert_eq!(engine.search("editedword").await, ["granite"]);
    assert!(engine.search("publicword").await.is_empty());
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn pages_are_complete_and_stable_while_articles_are_added(pool: PgPool) {
    let engine = Engine::new(&pool);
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
    engine.settle().await;
    let all_at_once = engine.search("granite").await;

    let mut paged = Vec::new();
    let mut cursor = None;
    loop {
        let page = engine.search_page("granite", cursor, "5").await.unwrap();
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
        engine.settle().await;
    }

    let original: Vec<String> = paged
        .iter()
        .filter(|article_slug| expected.contains(*article_slug))
        .cloned()
        .collect();
    assert_eq!(original, all_at_once);
    assert_eq!(paged.iter().collect::<HashSet<_>>().len(), paged.len());
    engine.clean_up().await;
}

async fn insert_article(
    pool: &PgPool,
    article: Uuid,
    author: IdentityId,
    article_slug: &str,
    document: &Value,
) {
    let revision = RevisionId::generate();
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO articles (id, slug, title, head_revision_id) VALUES ($1, $2, $2, $3)")
        .bind(article)
        .bind(article_slug)
        .bind(revision)
        .execute(&mut *transaction)
        .await
        .unwrap();
    let has_addresses: bool =
        sqlx::query_scalar("SELECT to_regclass('article_addresses') IS NOT NULL")
            .fetch_one(&mut *transaction)
            .await
            .unwrap();
    if has_addresses {
        sqlx::query(
            "INSERT INTO article_addresses (language, slug, article_id) VALUES ('und', $1, $2)",
        )
        .bind(article_slug)
        .bind(article)
        .execute(&mut *transaction)
        .await
        .unwrap();
    }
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
    let engine = Engine::new(&pool);
    apply_migrations_before(&pool, SEARCH_MIGRATION).await;
    let author = insert_author(&pool).await;
    let granite = document("Granite", "An igneous rock with a coarse texture.");
    insert_article(
        &pool,
        Uuid::now_v7(),
        author,
        "granite",
        &serde_json::to_value(&granite).unwrap(),
    )
    .await;
    insert_article(
        &pool,
        Uuid::now_v7(),
        author,
        "broken",
        &json!({ "schema": 99, "text": "igneous" }),
    )
    .await;
    insert_article(
        &pool,
        Uuid::now_v7(),
        author,
        "basalt",
        &serde_json::to_value(document("Basalt", "Another igneous rock.")).unwrap(),
    )
    .await;

    apply_all_migrations(&pool).await;
    let versions: Vec<i64> = sqlx::query_scalar("SELECT search_version FROM articles")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(versions.iter().collect::<HashSet<_>>().len(), 3);
    engine.settle().await;

    let found: HashSet<String> = engine.search("igneous").await.into_iter().collect();
    assert_eq!(
        found,
        HashSet::from(["granite".to_owned(), "basalt".to_owned()])
    );
    let postponed: Vec<(String, bool)> = sqlx::query_as(
        "SELECT articles.slug, outbox.available_at > now()
         FROM article_search_outbox AS outbox
         JOIN articles ON articles.id = outbox.article_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(postponed, [("broken".to_owned(), true)]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_articles_with_extreme_vocabulary_and_titles(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let words: Vec<String> = (0..250_000).map(|number| format!("w{number:x}")).collect();
    let mut builder = DocumentBuilder::new(&"ﷺ".repeat(300));
    for chunk in words.chunks(10_000) {
        builder.push(paragraph(&chunk.join(" ")));
    }
    create(&pool, author, "extreme", &builder.build()).await;

    engine.settle().await;
    assert_eq!(engine.search("w0 w1 w2").await, ["extreme"]);

    let longest = "長".repeat(300);
    create(&pool, author, "long-title", &document(&longest, "Text.")).await;
    engine.settle().await;
    assert_eq!(
        engine.search(&"長".repeat(200)).await,
        ["long-title"],
        "long titles stay searchable"
    );
    engine.clean_up().await;
}

fn router(pool: PgPool, search: Arc<SearchState>) -> Router {
    let state = AppState::new(
        pool,
        &RegistrationConfig::default(),
        &EmailVerificationConfig::default(),
        &SessionConfig::default(),
        &ArticleConfig::default(),
        TrustedProxies::default(),
        None,
    );
    build_router(state.with_search(search))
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
    let engine = Engine::new(&pool);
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
    engine.settle().await;
    let router = router(pool, Arc::clone(&engine.state));

    let response = get(&router, "/api/v1/search?q=+granite+", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.body,
        json!({
            "articles": [{
                "id": granite.article_id.as_uuid(),
                "slug": "granite",
                "language": "und",
                "text_kind": "article",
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
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn pages_through_results_with_the_returned_cursor(pool: PgPool) {
    let engine = Engine::new(&pool);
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
    engine.settle().await;
    let router = router(pool, Arc::clone(&engine.state));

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
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_parameters_with_stable_codes(pool: PgPool) {
    let engine = Engine::new(&pool);
    engine.settle().await;
    let router = router(pool, Arc::clone(&engine.state));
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
        ("/api/v1/search?q=a&language=xx", "invalid_language"),
        ("/api/v1/search?q=a&language=", "invalid_language"),
        (
            "/api/v1/search?q=a&language=de&language=en",
            "invalid_query",
        ),
        (
            "/api/v1/search?q=a&cursor=3.3f800000.0193d2f07a0070008000000000000001",
            "invalid_cursor",
        ),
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
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn records_index_updates_with_the_publication(pool: PgPool) {
    let author = insert_author(&pool).await;
    let first = create(&pool, author, "stone", &document("Stone", "First.")).await;
    assert_eq!(outbox_size(&pool).await, 1);
    sqlx::query("DELETE FROM article_search_outbox")
        .execute(&pool)
        .await
        .unwrap();

    publish(&pool, author, &first, &document("Stone", "Second."))
        .await
        .unwrap();
    assert_eq!(outbox_size(&pool).await, 1);
    sqlx::query("DELETE FROM article_search_outbox")
        .execute(&pool)
        .await
        .unwrap();

    publish(&pool, author, &first, &document("Stone", "Third."))
        .await
        .unwrap_err();
    assert_eq!(outbox_size(&pool).await, 0);

    let mut rolled_back = pool.begin().await.unwrap();
    sqlx::query("UPDATE articles SET search_version = search_version + 1")
        .execute(&mut *rolled_back)
        .await
        .unwrap();
    rolled_back.rollback().await.unwrap();
    assert_eq!(outbox_size(&pool).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn hides_outdated_hits_until_the_article_is_indexed_again(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let article = create(&pool, author, "stone", &document("Stone", "oldword")).await;
    engine.settle().await;
    publish(&pool, author, &article, &document("Stone", "newword"))
        .await
        .unwrap();

    assert!(engine.search("stone").await.is_empty());
    assert!(engine.search("oldword").await.is_empty());
    engine.settle().await;
    assert_eq!(engine.search("newword").await, ["stone"]);

    sqlx::query("UPDATE articles SET search_version = search_version + 1")
        .execute(&pool)
        .await
        .unwrap();
    assert!(engine.search("newword").await.is_empty());
    engine.settle().await;
    assert_eq!(engine.search("newword").await, ["stone"]);
    assert_eq!(outbox_size(&pool).await, 0);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_publishes_and_workers_leave_the_index_at_the_head(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let mut head = create(&pool, author, "stone", &document("Stone", "start")).await;
    engine.settle().await;

    for round in 0..5 {
        let first = document("Stone", &format!("left{round}"));
        let second = document("Stone", &format!("right{round}"));
        let (first, second, one, two, three) = tokio::join!(
            publish(&pool, author, &head, &first),
            publish(&pool, author, &head, &second),
            index_changed_articles(&pool, &engine.state),
            index_changed_articles(&pool, &engine.state),
            maintain_search_index(&pool, &engine.state),
        );
        for step in [one, two, three] {
            step.unwrap();
        }
        let (winner, word, other) = match (first, second) {
            (Ok(winner), Err(PublishRevisionError::Conflict { .. })) => (winner, "left", "right"),
            (Err(PublishRevisionError::Conflict { .. }), Ok(winner)) => (winner, "right", "left"),
            other => panic!("exactly one publish must succeed: {other:?}"),
        };
        engine.settle().await;
        let current = format!("{word}{round}");
        assert_eq!(engine.search(&current).await, ["stone"]);
        assert!(engine.search(&format!("{other}{round}")).await.is_empty());
        head = winner;
    }
    assert_eq!(index_names(&pool, "active").await.len(), 1);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn a_delayed_update_never_overwrites_a_newer_revision(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let first = create(&pool, author, "stone", &document("Stone", "startword")).await;
    engine.settle().await;
    let second = publish(&pool, author, &first, &document("Stone", "delayedword"))
        .await
        .unwrap();

    let mut connection = UnreliableConnection::open().await;
    connection.set(Connection::Held);
    let delayed = tokio::spawn({
        let pool = pool.clone();
        let state = connect(&connection.url, &engine.index_prefix);
        async move { index_changed_articles(&pool, &state).await }
    });
    connection.wait_until_held().await;
    publish(&pool, author, &second, &document("Stone", "latestword"))
        .await
        .unwrap();
    engine.settle().await;
    assert_eq!(engine.search("latestword").await, ["stone"]);

    connection.set(Connection::Forwarding);
    assert!(delayed.await.unwrap().unwrap());
    engine.settle().await;

    assert_eq!(engine.search("latestword").await, ["stone"]);
    assert!(engine.search("delayedword").await.is_empty());
    assert_eq!(outbox_size(&pool).await, 0);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn a_delayed_update_keeps_the_pending_update_of_a_newer_revision(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    engine.settle().await;
    let first = create(&pool, author, "stone", &document("Stone", "delayedword")).await;

    let mut connection = UnreliableConnection::open().await;
    connection.set(Connection::Held);
    let delayed = tokio::spawn({
        let pool = pool.clone();
        let state = connect(&connection.url, &engine.index_prefix);
        async move { index_changed_articles(&pool, &state).await }
    });
    connection.wait_until_held().await;
    publish(&pool, author, &first, &document("Stone", "latestword"))
        .await
        .unwrap();
    connection.set(Connection::Forwarding);
    assert!(delayed.await.unwrap().unwrap());

    assert_eq!(outbox_size(&pool).await, 1);
    engine.settle().await;
    assert_eq!(engine.search("latestword").await, ["stone"]);
    assert_eq!(outbox_size(&pool).await, 0);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn repeats_updates_whose_response_was_lost(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    engine.settle().await;
    create(&pool, author, "stone", &document("Stone", "firstword")).await;

    let connection = UnreliableConnection::open().await;
    connection.set(Connection::LosingResponses);
    let unreliable = connect(&connection.url, &engine.index_prefix);
    index_changed_articles(&pool, &unreliable)
        .await
        .unwrap_err();
    assert_eq!(outbox_size(&pool).await, 1);

    connection.set(Connection::Forwarding);
    assert!(index_changed_articles(&pool, &unreliable).await.unwrap());
    assert_eq!(outbox_size(&pool).await, 0);
    engine.settle().await;
    assert_eq!(engine.search("firstword").await, ["stone"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn resumes_updates_of_a_stopped_worker_after_its_lease(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    engine.settle().await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;

    let mut connection = UnreliableConnection::open().await;
    connection.set(Connection::Held);
    let stopped = tokio::spawn({
        let pool = pool.clone();
        let state = connect(&connection.url, &engine.index_prefix);
        async move { index_changed_articles(&pool, &state).await }
    });
    connection.wait_until_held().await;
    stopped.abort();
    assert!(stopped.await.unwrap_err().is_cancelled());

    engine.index_changes().await;
    assert_eq!(outbox_size(&pool).await, 1);

    sqlx::query("UPDATE article_search_outbox SET available_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    engine.settle().await;
    assert_eq!(engine.search("stone").await, ["stone"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn publishing_and_reading_survive_an_outage(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let first = create(&pool, author, "stone", &document("Stone", "beforeword")).await;
    engine.settle().await;

    let connection = UnreliableConnection::open().await;
    let state = connect(&connection.url, &engine.index_prefix);
    assert!(!maintain_search_index(&pool, &state).await.unwrap());
    let router = router(pool.clone(), Arc::clone(&state));
    let available = get(&router, "/api/v1/search?q=stone", None).await;
    assert_eq!(available.status, StatusCode::OK);

    connection.set(Connection::Refused);
    let unavailable = get(&router, "/api/v1/search?q=stone", None).await;
    assert_eq!(unavailable.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(unavailable.body["error"]["code"], "search_unavailable");
    assert_eq!(unavailable.headers[RETRY_AFTER], "30");
    assert!(!unavailable.headers.contains_key(CACHE_CONTROL));

    publish(&pool, author, &first, &document("Stone", "duringword"))
        .await
        .unwrap();
    create(&pool, author, "slate", &document("Slate", "duringword")).await;
    let article = get(&router, "/api/v1/articles/stone", None).await;
    assert_eq!(article.status, StatusCode::OK);
    for _ in 0..3 {
        index_changed_articles(&pool, &state).await.unwrap_err();
        maintain_search_index(&pool, &state).await.unwrap_err();
    }
    assert_eq!(outbox_size(&pool).await, 2);

    connection.set(Connection::Forwarding);
    while index_changed_articles(&pool, &state).await.unwrap() {}
    while maintain_search_index(&pool, &state).await.unwrap() {}
    assert_eq!(outbox_size(&pool).await, 0);
    let recovered = get(&router, "/api/v1/search?q=duringword", None).await;
    assert_eq!(recovered.status, StatusCode::OK);
    assert_eq!(recovered.body["articles"].as_array().unwrap().len(), 2);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn search_stays_unavailable_until_the_first_index_is_complete(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    let router = router(pool.clone(), Arc::clone(&engine.state));

    for _ in 0..3 {
        let response = get(&router, "/api/v1/search?q=stone", None).await;
        assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.body["error"]["code"], "search_unavailable");
        assert!(
            maintain_search_index(&pool, &engine.state).await.unwrap(),
            "creating, filling and activating an index are separate steps"
        );
    }

    let response = get(&router, "/api/v1/search?q=stone", None).await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body["articles"][0]["slug"], "stone");
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_missing_configuration_without_a_retry_hint(pool: PgPool) {
    let author = insert_author(&pool).await;
    let state = Arc::new(SearchState::default());
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    let router = router(pool.clone(), Arc::clone(&state));

    let response = get(&router, "/api/v1/search?q=stone", None).await;

    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.body["error"]["code"], "search_not_configured");
    assert!(!response.headers.contains_key(RETRY_AFTER));
    rebuild_search_index(&pool, &state).await.unwrap_err();
    assert_eq!(outbox_size(&pool).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn gives_up_on_a_search_engine_that_does_not_answer(pool: PgPool) {
    let engine = Engine::new(&pool);
    engine.settle().await;
    let connection = UnreliableConnection::open().await;
    let state = connect(&connection.url, &engine.index_prefix);
    assert!(!maintain_search_index(&pool, &state).await.unwrap());
    connection.set(Connection::Held);
    let router = router(pool.clone(), state);

    let response = tokio::time::timeout(
        Duration::from_secs(20),
        get(&router, "/api/v1/search?q=granite", None),
    )
    .await
    .unwrap();

    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.body["error"]["code"], "service_busy");
    assert_eq!(response.headers[RETRY_AFTER], "1");
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn rebuilds_in_the_background_without_losing_publications(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let changed = create(&pool, author, "changed", &document("Changed", "oldword")).await;
    create(&pool, author, "kept", &document("Kept", "keptword")).await;
    engine.settle().await;
    let previous = index_names(&pool, "active").await;

    rebuild_search_index(&pool, &engine.state).await.unwrap();
    assert_eq!(engine.search("keptword").await, ["kept"]);
    assert!(maintain_search_index(&pool, &engine.state).await.unwrap());

    publish(&pool, author, &changed, &document("Changed", "newword"))
        .await
        .unwrap();
    create(&pool, author, "added", &document("Added", "newword")).await;
    insert_article(
        &pool,
        Uuid::from_u128(1),
        author,
        "early",
        &serde_json::to_value(document("Early", "newword")).unwrap(),
    )
    .await;
    engine.index_changes().await;
    assert_eq!(outbox_size(&pool).await, 0);
    assert_eq!(index_names(&pool, "active").await, previous);
    assert_eq!(index_names(&pool, "building").await.len(), 1);

    engine.build_index().await;
    let active = index_names(&pool, "active").await;
    assert_eq!(active.len(), 1);
    assert_ne!(active, previous);
    let found: HashSet<String> = engine.search("newword").await.into_iter().collect();
    assert_eq!(
        found,
        ["changed", "added", "early"].map(str::to_owned).into()
    );
    assert_eq!(engine.search("keptword").await, ["kept"]);
    assert!(engine.search("oldword").await.is_empty());

    assert_eq!(index_names(&pool, "retired").await, previous);
    let (status, _) = engine.send(Method::Get, &previous[0], None).await;
    assert_eq!(status.as_u16(), 200);
    sqlx::query(
        "UPDATE article_search_indexes
         SET retired_at = retired_at - interval '1 hour'
         WHERE state = 'retired'",
    )
    .execute(&pool)
    .await
    .unwrap();
    engine.build_index().await;
    let (status, _) = engine.send(Method::Get, &previous[0], None).await;
    assert_eq!(status.as_u16(), 404);
    assert!(index_names(&pool, "retired").await.is_empty());
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn resumes_an_interrupted_build_where_it_stopped(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    insert_many_articles(&pool, author, 1_100).await;
    for _ in 0..2 {
        assert!(maintain_search_index(&pool, &engine.state).await.unwrap());
    }
    let name = index_names(&pool, "building").await;
    let progress: Option<Uuid> =
        sqlx::query_scalar("SELECT last_article_id FROM article_search_indexes")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(progress.is_some());

    let mut connection = UnreliableConnection::open().await;
    let state = connect(&connection.url, &engine.index_prefix);
    assert!(maintain_search_index(&pool, &state).await.unwrap());
    connection.set(Connection::Held);
    let stopped = tokio::spawn({
        let pool = pool.clone();
        async move { maintain_search_index(&pool, &state).await }
    });
    connection.wait_until_held().await;
    stopped.abort();
    assert!(stopped.await.unwrap_err().is_cancelled());
    assert!(!maintain_search_index(&pool, &engine.state).await.unwrap());

    sqlx::query("UPDATE article_search_indexes SET lease_expires_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    let restarted = connect(&engine_url(), &engine.index_prefix);
    while maintain_search_index(&pool, &restarted).await.unwrap() {}

    assert_eq!(index_names(&pool, "active").await, name);
    let (_, count) = engine
        .send(Method::Get, &format!("{}/_count", name[0]), None)
        .await;
    assert_eq!(count["count"], 1_100);
    engine.clean_up().await;
}

async fn insert_many_articles(pool: &PgPool, author: IdentityId, count: usize) {
    for number in 0..count {
        insert_article(
            pool,
            Uuid::now_v7(),
            author,
            &format!("article-{number}"),
            &serde_json::to_value(document(&format!("Article {number}"), "Text.")).unwrap(),
        )
        .await;
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn builds_a_missing_index_again(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    engine.settle().await;
    let lost = index_names(&pool, "active").await;
    engine.send(Method::Delete, &lost[0], None).await;

    create(&pool, author, "slate", &document("Slate", "Text.")).await;
    index_changed_articles(&pool, &engine.state)
        .await
        .unwrap_err();
    let (status, _) = engine
        .send(Method::Get, &format!("{}-write", lost[0]), None)
        .await;
    assert_eq!(status.as_u16(), 404, "writes never create an index");
    assert!(matches!(
        engine.search_page("stone", None, "10").await,
        Err(SearchArticlesError::Engine(_))
    ));

    engine.settle().await;
    assert_eq!(engine.search("stone").await, ["stone"]);
    assert_eq!(engine.search("slate").await, ["slate"]);
    assert_ne!(index_names(&pool, "active").await, lost);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn rebuilds_an_index_that_lost_documents(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    create(&pool, author, "slate", &document("Slate", "Text.")).await;
    engine.settle().await;

    let incomplete = index_names(&pool, "active").await;
    let newest: Uuid =
        sqlx::query_scalar("SELECT id FROM articles ORDER BY search_version DESC LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    let path = format!("{}/_doc/{newest}", incomplete[0]);
    let (status, _) = engine.send(Method::Delete, &path, None).await;
    assert_eq!(status.as_u16(), 200);
    engine.settle().await;
    let complete = index_names(&pool, "active").await;
    assert_ne!(complete, incomplete);
    assert_eq!(engine.search("slate").await, ["slate"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn rebuilds_after_the_database_was_restored(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let first = create(&pool, author, "stone", &document("Stone", "backupword")).await;
    engine.settle().await;
    let (version, sequence): (i64, i64) = sqlx::query_as(
        "SELECT articles.search_version, versions.last_value
         FROM articles, article_search_version_seq AS versions",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    publish(&pool, author, &first, &document("Stone", "lostword"))
        .await
        .unwrap();
    engine.settle().await;
    let before_restore = index_names(&pool, "active").await;

    sqlx::raw_sql(
        "ALTER TABLE articles DISABLE TRIGGER USER;
         TRUNCATE article_search_outbox",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE articles SET head_revision_id = $1, search_version = $2")
        .bind(first.revision_id)
        .bind(version)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("SELECT setval('article_search_version_seq', $1)")
        .bind(sequence)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::raw_sql("ALTER TABLE articles ENABLE TRIGGER USER")
        .execute(&pool)
        .await
        .unwrap();

    assert!(engine.search("lostword").await.is_empty());
    engine.settle().await;
    assert_ne!(index_names(&pool, "active").await, before_restore);
    assert_eq!(engine.search("backupword").await, ["stone"]);
    assert!(engine.search("lostword").await.is_empty());
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn fills_pages_past_outdated_hits_and_never_returns_an_empty_page(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    for number in 0..14 {
        create(
            &pool,
            author,
            &format!("article-{number:02}"),
            &document("Granite", "Text."),
        )
        .await;
    }
    engine.settle().await;
    let mark_outdated = |from: &'static str, to: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query(
                "UPDATE articles SET search_version = search_version + 1
                 WHERE slug BETWEEN $1 AND $2",
            )
            .bind(from)
            .bind(to)
            .execute(&pool)
            .await
            .unwrap();
        }
    };

    mark_outdated("article-01", "article-06").await;
    let first = engine.search_page("granite", None, "3").await.unwrap();
    assert_eq!(first.articles.len(), 3);
    let second = engine
        .search_page("granite", first.next_cursor, "50")
        .await
        .unwrap();
    let slugs: Vec<String> = [first.articles, second.articles]
        .concat()
        .into_iter()
        .map(|article| article.slug)
        .collect();
    let expected: Vec<String> = [0, 7, 8, 9, 10, 11, 12, 13]
        .map(|number| format!("article-{number:02}"))
        .into();
    assert_eq!(slugs, expected);
    assert_eq!(second.next_cursor, None);

    mark_outdated("article-00", "article-11").await;
    assert!(matches!(
        engine.search_page("granite", None, "1").await,
        Err(SearchArticlesError::Outdated)
    ));
    mark_outdated("article-12", "article-13").await;
    let none = engine.search_page("granite", None, "50").await.unwrap();
    assert!(none.articles.is_empty());
    assert_eq!(none.next_cursor, None);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn matches_prefixes_of_any_length_and_plane(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    for (article_slug, body) in [
        ("long", "Donaudampfschifffahrtsgesellschaft"),
        ("gothic", "\u{10332}\u{10330}\u{10334}\u{10335}\u{10336}"),
        ("ideographs", "\u{20000}\u{20001}\u{20002}"),
    ] {
        create(&pool, author, article_slug, &document("Title", body)).await;
    }
    engine.settle().await;

    for (query, expected) in [
        ("don", "long"),
        ("donau", "long"),
        ("donaud", "long"),
        ("donaudampfschifffahrts", "long"),
        ("\u{10332}\u{10330}\u{10334}", "gothic"),
        ("\u{10332}\u{10330}\u{10334}\u{10335}", "gothic"),
        ("\u{20000}", "ideographs"),
        ("\u{20001}\u{20002}", "ideographs"),
    ] {
        assert_eq!(engine.search(query).await, [expected], "{query}");
    }
    assert!(engine.search("donaux").await.is_empty());
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn filters_results_by_language_on_every_page(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    for (article_slug, language) in [
        ("german", "de"),
        ("austrian", "de-AT"),
        ("swiss", "de-CH"),
        ("english", "en"),
        ("simplified", "zh-Hans"),
        ("traditional", "zh-Hant"),
        ("undetermined", "und"),
    ] {
        let article = create(&pool, author, article_slug, &document("Granite", "Text.")).await;
        if language != "und" {
            change_language(&pool, author, &article, "und", language).await;
        }
    }
    engine.settle().await;

    for (language, expected) in [
        ("de", vec!["german", "austrian", "swiss"]),
        ("de-AT", vec!["austrian"]),
        ("de-DE", vec![]),
        ("zh", vec!["simplified", "traditional"]),
        ("und", vec!["undetermined"]),
    ] {
        assert_eq!(
            engine.search_in(language, "granite").await,
            expected,
            "{language}"
        );
    }
    assert_eq!(engine.search("granite").await.len(), 7);

    let router = router(pool.clone(), Arc::clone(&engine.state));
    let response = get(&router, "/api/v1/search?q=granite&language=DE-at", None).await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body["articles"].as_array().unwrap().len(), 1);
    assert_eq!(response.body["articles"][0]["language"], "de-AT");
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn moves_articles_to_their_new_language_without_outdated_results(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let article = create(&pool, author, "stone", &document("Stone", "Text.")).await;
    engine.settle().await;
    assert_eq!(engine.search_in("und", "stone").await, ["stone"]);

    change_language(&pool, author, &article, "und", "de").await;
    assert_eq!(outbox_size(&pool).await, 1);
    for language in ["und", "de"] {
        assert!(engine.search_in(language, "stone").await.is_empty());
    }

    engine.settle().await;
    assert_eq!(outbox_size(&pool).await, 0);
    assert_eq!(engine.search_in("de", "stone").await, ["stone"]);
    assert!(engine.search_in("und", "stone").await.is_empty());
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_language_changes_and_publishes_reach_the_index(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let mut head = create(&pool, author, "stone", &document("Stone", "start")).await;
    engine.settle().await;

    let mut current = "und";
    for (round, language) in ["de", "en", "fr", "de-AT", "es"].into_iter().enumerate() {
        let word = format!("round{round}");
        let edited = document("Stone", &word);
        let (published, (), indexed, maintained) = tokio::join!(
            publish(&pool, author, &head, &edited),
            change_language(&pool, author, &head, current, language),
            index_changed_articles(&pool, &engine.state),
            maintain_search_index(&pool, &engine.state),
        );
        indexed.unwrap();
        maintained.unwrap();
        engine.settle().await;
        assert_eq!(engine.search_in(language, &word).await, ["stone"]);
        assert!(engine.search_in(current, &word).await.is_empty());
        head = published.unwrap();
        current = language;
    }
    assert_eq!(outbox_size(&pool).await, 0);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn a_delayed_update_never_restores_an_earlier_language(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let article = create(&pool, author, "stone", &document("Stone", "Text.")).await;
    engine.settle().await;
    change_language(&pool, author, &article, "und", "de").await;

    let mut connection = UnreliableConnection::open().await;
    connection.set(Connection::Held);
    let delayed = tokio::spawn({
        let pool = pool.clone();
        let state = connect(&connection.url, &engine.index_prefix);
        async move { index_changed_articles(&pool, &state).await }
    });
    connection.wait_until_held().await;
    change_language(&pool, author, &article, "de", "en").await;
    engine.settle().await;
    connection.set(Connection::Forwarding);
    assert!(delayed.await.unwrap().unwrap());
    engine.settle().await;

    assert_eq!(engine.search_in("en", "stone").await, ["stone"]);
    assert!(engine.search_in("de", "stone").await.is_empty());
    assert_eq!(outbox_size(&pool).await, 0);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_language_changes_during_a_rebuild(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let built_first = create(&pool, author, "first", &document("Stone", "Text.")).await;
    insert_many_articles(&pool, author, 600).await;
    let built_last = create(&pool, author, "last", &document("Stone", "Text.")).await;
    engine.settle().await;

    rebuild_search_index(&pool, &engine.state).await.unwrap();
    assert!(maintain_search_index(&pool, &engine.state).await.unwrap());
    change_language(&pool, author, &built_first, "und", "de").await;
    change_language(&pool, author, &built_last, "und", "de-AT").await;
    engine.index_changes().await;
    engine.refresh().await;
    assert_eq!(index_names(&pool, "building").await.len(), 1);
    assert_eq!(engine.search_in("de", "stone").await, ["first", "last"]);

    engine.build_index().await;
    assert!(index_names(&pool, "building").await.is_empty());
    assert_eq!(engine.search_in("de", "stone").await, ["first", "last"]);
    assert!(engine.search_in("und", "stone").await.is_empty());
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn delivers_language_changes_after_an_outage(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let article = create(&pool, author, "stone", &document("Stone", "Text.")).await;
    engine.settle().await;

    let connection = UnreliableConnection::open().await;
    let state = connect(&connection.url, &engine.index_prefix);
    for (mode, expected, language) in [
        (Connection::Refused, "und", "de"),
        (Connection::LosingResponses, "de", "en"),
    ] {
        connection.set(mode);
        change_language(&pool, author, &article, expected, language).await;
        index_changed_articles(&pool, &state).await.unwrap_err();
        assert_eq!(outbox_size(&pool).await, 1);
    }

    connection.set(Connection::Forwarding);
    while index_changed_articles(&pool, &state).await.unwrap() {}
    engine.refresh().await;
    assert_eq!(outbox_size(&pool).await, 0);
    assert_eq!(engine.search_in("en", "stone").await, ["stone"]);
    assert!(engine.search_in("de", "stone").await.is_empty());
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn starts_a_lost_build_again_after_a_structure_change(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    let previous = engine.use_previous_structure().await;
    for _ in 0..2 {
        assert!(maintain_search_index(&pool, &engine.state).await.unwrap());
    }
    let lost = index_names(&pool, "building").await;
    engine.send(Method::Delete, &lost[0], None).await;

    engine.settle().await;
    let active = index_names(&pool, "active").await;
    assert_eq!(active.len(), 1);
    assert_ne!(active, [previous.as_str()]);
    assert_ne!(active, lost);
    assert_eq!(engine.search("stone").await, ["stone"]);
    engine.clean_up().await;
}

fn document_filling_a_batch() -> Value {
    let mut document = serde_json::to_value(document("Large", "Text.")).unwrap();
    let text = document["nodes"]
        .as_object_mut()
        .unwrap()
        .values_mut()
        .find(|node| node["type"] == "text")
        .unwrap();
    let words = "lorem ipsum ".repeat(800);
    text["blocks"] = (0..480)
        .map(|_| paragraph(&words)["blocks"][0].clone())
        .collect();
    document
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_changes_made_while_a_rebuild_starts(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let large = document_filling_a_batch();
    insert_article(&pool, Uuid::from_u128(1), author, "large", &large).await;
    let article = create(&pool, author, "stone", &document("Stone", "oldword")).await;
    engine.settle().await;
    sqlx::query("UPDATE articles SET search_version = 0")
        .execute(&pool)
        .await
        .unwrap();

    let mut connection = UnreliableConnection::open().await;
    connection.set(Connection::Held);
    let delayed = tokio::spawn({
        let pool = pool.clone();
        let state = connect(&connection.url, &engine.index_prefix);
        async move { index_changed_articles(&pool, &state).await }
    });
    connection.wait_until_held().await;
    rebuild_search_index(&pool, &engine.state).await.unwrap();
    engine.build_index().await;
    publish(&pool, author, &article, &document("Stone", "newword"))
        .await
        .unwrap();
    connection.set(Connection::Forwarding);
    assert!(delayed.await.unwrap().unwrap());

    engine.settle().await;
    assert_eq!(outbox_size(&pool).await, 0);
    assert_eq!(engine.search("newword").await, ["stone"]);
    engine.clean_up().await;
}

async fn expire_leases(pool: &PgPool) {
    sqlx::query("UPDATE article_search_indexes SET lease_expires_at = now()")
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn search_continues_during_a_structure_change(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let stone = create(&pool, author, "stone", &document("Stone", "oldword")).await;
    let slate = create(&pool, author, "slate", &document("Slate", "keptword")).await;
    let previous = engine.use_previous_structure().await;
    let router = router(pool.clone(), Arc::clone(&engine.state));
    let mut steps = 0;

    while index_names(&pool, "active").await == [previous.as_str()] {
        let found = get(&router, "/api/v1/search?q=keptword", None).await;
        assert_eq!(found.status, StatusCode::OK);
        assert_eq!(found.body["articles"][0]["slug"], "slate");
        let filtered = get(&router, "/api/v1/search?q=keptword&language=de", None).await;
        assert_eq!(filtered.status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(filtered.body["error"]["code"], "search_unavailable");
        assert_eq!(filtered.headers[RETRY_AFTER], "30");

        steps += 1;
        assert!(maintain_search_index(&pool, &engine.state).await.unwrap());
        if steps == 2 {
            publish(&pool, author, &stone, &document("Stone", "newword"))
                .await
                .unwrap();
            change_language(&pool, author, &slate, "und", "de").await;
            create(&pool, author, "basalt", &document("Basalt", "newword")).await;
            engine.index_changes().await;
            engine.refresh().await;
            let found: HashSet<String> = engine.search("newword").await.into_iter().collect();
            assert_eq!(found, ["stone", "basalt"].map(str::to_owned).into());
        }
    }

    assert_eq!(steps, 4);
    assert_eq!(outbox_size(&pool).await, 0);
    assert_eq!(engine.search_in("de", "keptword").await, ["slate"]);
    assert!(engine.search_in("en", "keptword").await.is_empty());
    assert!(engine.search("oldword").await.is_empty());
    assert_eq!(engine.search("newword").await.len(), 2);

    engine.build_index().await;
    assert_eq!(index_names(&pool, "retired").await, [previous.as_str()]);
    assert!(engine.exists(&previous).await);
    sqlx::query(
        "UPDATE article_search_indexes
         SET retired_at = retired_at - interval '1 hour'
         WHERE state = 'retired'",
    )
    .execute(&pool)
    .await
    .unwrap();
    engine.build_index().await;
    assert!(!engine.exists(&previous).await);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_changes_survive_a_structure_change_of_two_servers(pool: PgPool) {
    const ARTICLES: usize = 12;

    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    insert_many_articles(&pool, author, 600).await;
    let mut articles = Vec::new();
    for number in 0..ARTICLES {
        let title = format!("Changing {number}");
        articles.push(
            create(
                &pool,
                author,
                &format!("changing-{number}"),
                &document(&title, "round0000"),
            )
            .await,
        );
    }
    create(&pool, author, "constant", &document("Constant", "Text.")).await;
    let previous = engine.use_previous_structure().await;

    let servers: Vec<_> = (0..2)
        .map(|_| connect(&engine_url(), &engine.index_prefix))
        .collect();
    for server in &servers {
        maintain_search_index(&pool, server).await.unwrap();
    }
    let (finished, is_finished) = watch::channel(false);
    let mut workers = Vec::new();
    for server in &servers {
        let (indexing_pool, indexing_server) = (pool.clone(), Arc::clone(server));
        let is_indexing_finished = is_finished.clone();
        workers.push(tokio::spawn(async move {
            while !*is_indexing_finished.borrow() {
                index_changed_articles(&indexing_pool, &indexing_server)
                    .await
                    .unwrap();
            }
        }));
        let (building_pool, building_server) = (pool.clone(), Arc::clone(server));
        let is_building_finished = is_finished.clone();
        workers.push(tokio::spawn(async move {
            while !*is_building_finished.borrow() {
                maintain_search_index(&building_pool, &building_server)
                    .await
                    .unwrap();
            }
        }));
        let (searching_pool, searching_server) = (pool.clone(), Arc::clone(server));
        let is_searching_finished = is_finished.clone();
        workers.push(tokio::spawn(async move {
            while !*is_searching_finished.borrow() {
                let page = search_articles(
                    &searching_pool,
                    &searching_server,
                    &ArticleSearch::parse("constant").unwrap(),
                    None,
                    SearchPageSize::default(),
                )
                .await
                .unwrap();
                assert_eq!(page.articles.len(), 1);
            }
        }));
    }

    let mut languages = ["und"; ARTICLES];
    let mut round = 0;
    let mut rounds_after_switch = 0;
    while rounds_after_switch < 2 {
        round += 1;
        assert!(round < 1_000, "the new index never becomes active");
        if index_names(&pool, "active").await != [previous.as_str()] {
            rounds_after_switch += 1;
        }
        let translator = insert_account(&pool, &format!("translator{round}")).await;
        for (number, article) in articles.iter_mut().enumerate() {
            if (number + round) % 3 == 0 {
                let next = if languages[number] == "de" {
                    "en"
                } else {
                    "de"
                };
                change_language(&pool, translator, article, languages[number], next).await;
                languages[number] = next;
            }
            let changed = document(&format!("Changing {number}"), &format!("round{round:04}"));
            *article = publish(&pool, author, article, &changed).await.unwrap();
        }
    }
    tokio::time::timeout(Duration::from_secs(60), async {
        while outbox_size(&pool).await > 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    finished.send(true).unwrap();
    for worker in workers {
        worker.await.unwrap();
    }

    engine.settle().await;
    engine.refresh().await;
    let found = engine.search(&format!("round{round:04}")).await;
    assert_eq!(found.len(), ARTICLES);
    assert_eq!(found.iter().collect::<HashSet<_>>().len(), ARTICLES);
    assert!(engine.search("round0001").await.is_empty());
    for language in ["de", "en"] {
        let expected = languages.iter().filter(|found| **found == language).count();
        let found = engine.search_in(language, "changing").await;
        assert_eq!(found.len(), expected, "{language}");
    }
    let active = index_names(&pool, "active").await;
    assert_eq!(active.len(), 1);
    assert!(index_names(&pool, "building").await.is_empty());
    let (_, count) = engine
        .send(Method::Get, &format!("{}/_count", active[0]), None)
        .await;
    assert_eq!(count["count"], 600 + ARTICLES + 1);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn a_server_delayed_during_verification_never_changes_the_active_index(pool: PgPool) {
    overtake_a_delayed_server(pool, Connection::Held).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn a_server_delayed_before_activation_never_changes_the_active_index(pool: PgPool) {
    overtake_a_delayed_server(pool, Connection::HoldingUpdates).await;
}

async fn overtake_a_delayed_server(pool: PgPool, delay: Connection) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    engine.settle().await;
    rebuild_search_index(&pool, &engine.state).await.unwrap();
    let mut connection = UnreliableConnection::open().await;
    let delayed_server = connect(&connection.url, &engine.index_prefix);
    assert!(maintain_search_index(&pool, &delayed_server).await.unwrap());
    connection.set(delay);
    let delayed = tokio::spawn({
        let pool = pool.clone();
        async move { maintain_search_index(&pool, &delayed_server).await }
    });
    connection.wait_until_held().await;
    let overtaken = index_names(&pool, "building").await;

    expire_leases(&pool).await;
    engine.build_index().await;
    assert_eq!(index_names(&pool, "active").await, overtaken);
    rebuild_search_index(&pool, &engine.state).await.unwrap();
    engine.build_index().await;
    let active = index_names(&pool, "active").await;
    assert_ne!(active, overtaken);

    connection.set(Connection::Forwarding);
    delayed.await.unwrap().unwrap();
    assert_eq!(index_names(&pool, "active").await, active);
    assert!(index_names(&pool, "building").await.is_empty());
    assert_eq!(engine.search("stone").await, ["stone"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn adds_lost_articles_before_an_index_becomes_active(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    create(&pool, author, "slate", &document("Slate", "Text.")).await;
    engine.settle().await;
    rebuild_search_index(&pool, &engine.state).await.unwrap();
    assert!(maintain_search_index(&pool, &engine.state).await.unwrap());
    let building = index_names(&pool, "building").await;
    engine.lose_articles(&building[0]).await;

    engine.build_index().await;

    assert_eq!(index_names(&pool, "active").await, building);
    assert_eq!(engine.search("stone").await, ["stone"]);
    assert_eq!(engine.search("slate").await, ["slate"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn never_activates_an_index_that_stays_incomplete(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let stone = create(&pool, author, "stone", &document("Stone", "Text.")).await;
    engine.settle().await;
    let active = index_names(&pool, "active").await;
    rebuild_search_index(&pool, &engine.state).await.unwrap();
    assert!(maintain_search_index(&pool, &engine.state).await.unwrap());
    let building = index_names(&pool, "building").await;
    let path = format!("{}/_doc/{}", building[0], stone.article_id.as_uuid());
    let (status, _) = engine.send(Method::Delete, &path, None).await;
    assert_eq!(status.as_u16(), 200);

    engine.build_index().await;

    assert_eq!(index_names(&pool, "active").await, active);
    assert!(index_names(&pool, "building").await.is_empty());
    assert!(!engine.exists(&building[0]).await);
    assert_eq!(engine.search("stone").await, ["stone"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_active_index_while_a_new_one_would_hide_articles(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    insert_many_articles(&pool, author, 11).await;
    engine.settle().await;
    let active = index_names(&pool, "active").await;
    rebuild_search_index(&pool, &engine.state).await.unwrap();
    assert!(maintain_search_index(&pool, &engine.state).await.unwrap());
    let building = index_names(&pool, "building").await;
    engine.lose_articles(&building[0]).await;
    sqlx::query(
        "INSERT INTO article_search_outbox (article_id, search_version, available_at)
         SELECT id, search_version, now() + interval '1 hour' FROM articles",
    )
    .execute(&pool)
    .await
    .unwrap();

    assert!(!maintain_search_index(&pool, &engine.state).await.unwrap());
    assert_eq!(index_names(&pool, "active").await, active);
    assert_eq!(index_names(&pool, "building").await, building);
    assert_eq!(engine.search("article").await.len(), 11);
    let is_postponed: bool = sqlx::query_scalar(
        "SELECT lease_expires_at > now() + interval '50 seconds'
         FROM article_search_indexes WHERE state = 'building'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(is_postponed);

    sqlx::query("UPDATE article_search_outbox SET available_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    engine.index_changes().await;
    expire_leases(&pool).await;
    engine.build_index().await;
    assert_eq!(index_names(&pool, "active").await, building);
    assert_eq!(engine.search("article").await.len(), 11);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn gives_up_a_blocked_build_and_tries_again_later(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    let previous = engine.use_previous_structure().await;
    assert!(maintain_search_index(&pool, &engine.state).await.unwrap());
    let blocked = index_names(&pool, "building").await;
    let (status, _) = engine
        .send(
            Method::Put,
            &format!("{}/_settings", blocked[0]),
            Some(json!({ "index.blocks.write": true })),
        )
        .await;
    assert_eq!(status.as_u16(), 200);

    assert!(maintain_search_index(&pool, &engine.state).await.unwrap());
    assert!(!maintain_search_index(&pool, &engine.state).await.unwrap());
    assert!(index_names(&pool, "building").await.is_empty());
    assert!(!engine.exists(&blocked[0]).await);
    create(&pool, author, "slate", &document("Slate", "Text.")).await;
    engine.index_changes().await;
    engine.refresh().await;
    assert_eq!(engine.search("slate").await, ["slate"]);
    assert_eq!(index_names(&pool, "active").await, [previous.as_str()]);

    expire_leases(&pool).await;
    engine.settle().await;
    let active = index_names(&pool, "active").await;
    assert_ne!(active, [previous.as_str()]);
    assert_ne!(active, blocked);
    assert_eq!(engine.search("slate").await, ["slate"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn gives_up_a_build_that_keeps_failing(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    engine.settle().await;
    let active = index_names(&pool, "active").await;
    rebuild_search_index(&pool, &engine.state).await.unwrap();
    assert!(maintain_search_index(&pool, &engine.state).await.unwrap());
    let failing = index_names(&pool, "building").await;
    let (status, _) = engine
        .send(Method::Post, &format!("{}/_close", failing[0]), None)
        .await;
    assert_eq!(status.as_u16(), 200);

    for _ in 0..4 {
        maintain_search_index(&pool, &engine.state)
            .await
            .unwrap_err();
        assert_eq!(index_names(&pool, "building").await, failing);
        assert_eq!(engine.search("stone").await, ["stone"]);
    }
    assert!(maintain_search_index(&pool, &engine.state).await.unwrap());
    assert!(index_names(&pool, "building").await.is_empty());
    assert_eq!(index_names(&pool, "active").await, active);

    assert!(!maintain_search_index(&pool, &engine.state).await.unwrap());
    expire_leases(&pool).await;
    engine.build_index().await;
    let replaced = index_names(&pool, "active").await;
    assert_ne!(replaced, active);
    assert_ne!(replaced, failing);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn an_outage_never_discards_a_build(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    engine.settle().await;
    rebuild_search_index(&pool, &engine.state).await.unwrap();
    let building = index_names(&pool, "building").await;
    let connection = UnreliableConnection::open().await;
    let server = connect(&connection.url, &engine.index_prefix);
    assert!(maintain_search_index(&pool, &server).await.unwrap());

    connection.set(Connection::Refused);
    for _ in 0..8 {
        maintain_search_index(&pool, &server).await.unwrap_err();
    }
    assert_eq!(index_names(&pool, "building").await, building);

    connection.set(Connection::Forwarding);
    while maintain_search_index(&pool, &server).await.unwrap() {}
    assert_eq!(index_names(&pool, "active").await, building);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn stays_available_after_the_database_was_restored(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let stone = create(&pool, author, "stone", &document("Stone", "Text.")).await;
    create(&pool, author, "slate", &document("Slate", "Text.")).await;
    engine.settle().await;
    let restored = index_names(&pool, "active").await;
    engine
        .store_lost_revision(&restored[0], &stone, 5_000)
        .await;
    create(&pool, author, "basalt", &document("Basalt", "Text.")).await;

    let restarted = connect(&engine_url(), &engine.index_prefix);
    let router = router(pool.clone(), Arc::clone(&restarted));
    let unverified = get(&router, "/api/v1/search?q=slate", None).await;
    assert_eq!(unverified.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(unverified.body["error"]["code"], "search_unavailable");

    assert!(maintain_search_index(&pool, &restarted).await.unwrap());
    let lowest_waiting: i64 =
        sqlx::query_scalar("SELECT min(search_version) FROM article_search_outbox")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(lowest_waiting > 5000);
    assert_eq!(index_names(&pool, "active").await, restored);
    assert_eq!(index_names(&pool, "building").await.len(), 1);
    let available = get(&router, "/api/v1/search?q=slate", None).await;
    assert_eq!(available.status, StatusCode::OK);
    assert_eq!(available.body["articles"][0]["slug"], "slate");
    let lost = get(&router, "/api/v1/search?q=lostword", None).await;
    assert_eq!(lost.status, StatusCode::OK);
    assert_eq!(lost.body["articles"], json!([]));

    engine.settle().await;
    assert_ne!(index_names(&pool, "active").await, restored);
    assert_eq!(engine.search("stone").await, ["stone"]);
    assert_eq!(engine.search("basalt").await, ["basalt"]);
    assert!(engine.search("lostword").await.is_empty());
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn leaves_the_index_of_a_newer_server_alone(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    engine.settle().await;
    let active = index_names(&pool, "active").await;
    sqlx::query(
        "INSERT INTO article_search_indexes (name, structure) VALUES ('newer', 'opensearch-999')",
    )
    .execute(&pool)
    .await
    .unwrap();
    create(&pool, author, "slate", &document("Slate", "Text.")).await;

    let restarted = connect(&engine_url(), &engine.index_prefix);
    for server in [&engine.state, &restarted] {
        assert!(!maintain_search_index(&pool, server).await.unwrap());
        assert!(!index_changed_articles(&pool, server).await.unwrap());
    }
    assert_eq!(index_names(&pool, "building").await, ["newer"]);
    assert_eq!(index_names(&pool, "active").await, active);
    assert_eq!(outbox_size(&pool).await, 1);
    assert_eq!(engine.search("stone").await, ["stone"]);

    rebuild_search_index(&pool, &engine.state).await.unwrap();
    engine.settle().await;
    assert_eq!(outbox_size(&pool).await, 0);
    assert_eq!(engine.search("slate").await, ["slate"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn replaces_an_index_of_an_unknown_structure(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    sqlx::query(
        "INSERT INTO article_search_indexes (name, structure, state)
         VALUES ('foreign', 'other-7', 'active')",
    )
    .execute(&pool)
    .await
    .unwrap();
    create(&pool, author, "stone", &document("Stone", "Text.")).await;

    assert!(!index_changed_articles(&pool, &engine.state).await.unwrap());
    engine.settle().await;

    assert_eq!(index_names(&pool, "retired").await, ["foreign"]);
    assert_eq!(engine.search("stone").await, ["stone"]);
    assert_eq!(outbox_size(&pool).await, 0);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn never_deletes_an_index_the_database_does_not_know(pool: PgPool) {
    let engine = Engine::new(&pool);
    let unknown = format!("{}-articles-v2-unknown", engine.index_prefix);
    let (status, _) = engine.send(Method::Put, &unknown, None).await;
    assert_eq!(status.as_u16(), 200);

    engine.settle().await;

    assert!(engine.exists(&unknown).await);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn notices_a_restored_database_after_new_publications(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let stone = create(&pool, author, "stone", &document("Stone", "Text.")).await;
    engine.settle().await;
    let restored = index_names(&pool, "active").await;
    engine
        .store_lost_revision(&restored[0], &stone, 5_000)
        .await;
    sqlx::query("SELECT setval('article_search_version_seq', 6000)")
        .execute(&pool)
        .await
        .unwrap();
    create(&pool, author, "slate", &document("Slate", "Text.")).await;
    engine.index_changes().await;
    engine.refresh().await;
    assert!(engine.search("stone").await.is_empty());

    let restarted = connect(&engine_url(), &engine.index_prefix);
    while maintain_search_index(&pool, &restarted).await.unwrap() {}

    assert_ne!(index_names(&pool, "active").await, restored);
    assert_eq!(engine.search("stone").await, ["stone"]);
    assert_eq!(engine.search("slate").await, ["slate"]);
    assert!(engine.search("lostword").await.is_empty());
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn serves_a_restored_database_although_no_index_can_be_created(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let stone = create(&pool, author, "stone", &document("Stone", "Text.")).await;
    create(&pool, author, "slate", &document("Slate", "Text.")).await;
    engine.settle().await;
    let restored = index_names(&pool, "active").await;
    engine
        .store_lost_revision(&restored[0], &stone, 5_000)
        .await;
    let template = format!("_index_template/{}", engine.index_prefix);
    let conflict = json!({
        "index_patterns": [format!("{}-*", engine.index_prefix)],
        "template": {
            "mappings": { "properties": {
                "title_key": { "properties": { "conflict": { "type": "keyword" } } }
            } }
        }
    });
    let (status, body) = engine.send(Method::Put, &template, Some(conflict)).await;
    assert_eq!(status.as_u16(), 200, "{body}");

    let restarted = connect(&engine_url(), &engine.index_prefix);
    let router = router(pool.clone(), Arc::clone(&restarted));
    while maintain_search_index(&pool, &restarted).await.unwrap() {}
    assert_eq!(index_names(&pool, "active").await, restored);
    assert!(index_names(&pool, "building").await.is_empty());
    let found = get(&router, "/api/v1/search?q=slate", None).await;
    assert_eq!(found.status, StatusCode::OK);
    assert_eq!(found.body["articles"][0]["slug"], "slate");

    let (status, _) = engine.send(Method::Delete, &template, None).await;
    assert_eq!(status.as_u16(), 200);
    expire_leases(&pool).await;
    while maintain_search_index(&pool, &restarted).await.unwrap() {}
    assert_ne!(index_names(&pool, "active").await, restored);
    assert_eq!(engine.search("stone").await, ["stone"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn a_broken_build_never_stops_a_restarted_server(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    engine.settle().await;
    let active = index_names(&pool, "active").await;
    rebuild_search_index(&pool, &engine.state).await.unwrap();
    let broken = index_names(&pool, "building").await;
    let (status, _) = engine
        .send(Method::Post, &format!("{}/_close", broken[0]), None)
        .await;
    assert_eq!(status.as_u16(), 200);

    let restarted = connect(&engine_url(), &engine.index_prefix);
    let router = router(pool.clone(), Arc::clone(&restarted));
    for _ in 0..4 {
        maintain_search_index(&pool, &restarted).await.unwrap_err();
        let found = get(&router, "/api/v1/search?q=stone", None).await;
        assert_eq!(found.status, StatusCode::OK);
        assert_eq!(found.body["articles"][0]["slug"], "stone");
    }
    assert!(maintain_search_index(&pool, &restarted).await.unwrap());
    assert!(index_names(&pool, "building").await.is_empty());
    assert_eq!(index_names(&pool, "active").await, active);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn replaces_a_lost_index_although_its_replacement_was_postponed(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    let lost = engine.use_previous_structure().await;
    sqlx::query(
        "UPDATE article_search_indexes
         SET failures = 8, lease_expires_at = now() + interval '6 hours'",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert!(!maintain_search_index(&pool, &engine.state).await.unwrap());
    engine.send(Method::Delete, &lost, None).await;

    engine.settle().await;

    assert_ne!(index_names(&pool, "active").await, [lost.as_str()]);
    assert_eq!(engine.search("stone").await, ["stone"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_an_index_whose_creation_was_not_confirmed(pool: PgPool) {
    let engine = Engine::new(&pool);
    let connection = UnreliableConnection::open().await;
    let server = connect(&connection.url, &engine.index_prefix);
    connection.set(Connection::LosingResponses);

    rebuild_search_index(&pool, &server).await.unwrap_err();

    let path = format!("{}-*/_alias", engine.index_prefix);
    let (_, remaining) = engine.send(Method::Get, &path, None).await;
    assert_eq!(remaining, json!({}));
    engine.settle().await;
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn a_copied_database_never_changes_the_original_index(pool: PgPool) {
    let original = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let stone = create(&pool, author, "stone", &document("Stone", "oldword")).await;
    original.settle().await;
    let index = index_names(&pool, "active").await;

    let copy = Engine::new(&pool);
    assert!(!maintain_search_index(&pool, &copy.state).await.unwrap());
    assert_eq!(index_names(&pool, "active").await, index);
    assert!(index_names(&pool, "building").await.is_empty());
    sqlx::query("UPDATE article_search_indexes SET lease_expires_at = now() - interval '1 hour'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(copy.search("oldword").await, ["stone"]);
    publish(&pool, author, &stone, &document("Stone", "newword"))
        .await
        .unwrap();
    copy.settle().await;
    assert_eq!(index_names(&pool, "retired").await, index);
    sqlx::query(
        "UPDATE article_search_indexes
         SET created_at = created_at - interval '2 days',
             retired_at = retired_at - interval '2 days'
         WHERE state = 'retired'",
    )
    .execute(&pool)
    .await
    .unwrap();
    copy.build_index().await;

    assert_eq!(copy.search("newword").await, ["stone"]);
    assert_ne!(index_names(&pool, "active").await, index);
    assert!(index_names(&pool, "retired").await.is_empty());
    let path = format!("{}/_doc/{}", index[0], stone.article_id.as_uuid());
    let (status, kept) = original.send(Method::Get, &path, None).await;
    assert_eq!(status.as_u16(), 200);
    assert_eq!(kept["_source"]["body_text"], "oldword");
    original.clean_up().await;
    copy.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn searches_the_previous_index_after_a_newer_server_switched(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let stone = create(&pool, author, "stone", &document("Stone", "oldword")).await;
    create(&pool, author, "slate", &document("Slate", "keptword")).await;
    engine.settle().await;
    sqlx::raw_sql(
        "UPDATE article_search_indexes SET state = 'retired', retired_at = now();
         INSERT INTO article_search_indexes (name, structure, state)
         VALUES ('newer', 'opensearch-999', 'active')",
    )
    .execute(&pool)
    .await
    .unwrap();
    publish(&pool, author, &stone, &document("Stone", "newword"))
        .await
        .unwrap();

    assert!(!maintain_search_index(&pool, &engine.state).await.unwrap());
    assert!(!index_changed_articles(&pool, &engine.state).await.unwrap());
    assert_eq!(engine.search("keptword").await, ["slate"]);
    assert!(engine.search("oldword").await.is_empty());
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn servers_with_different_prefixes_never_replace_each_others_builds(pool: PgPool) {
    let first = Engine::new(&pool);
    let second = Engine::new(&pool);
    let author = insert_author(&pool).await;
    create(&pool, author, "stone", &document("Stone", "Text.")).await;
    assert!(maintain_search_index(&pool, &first.state).await.unwrap());
    let building = index_names(&pool, "building").await;

    for _ in 0..3 {
        assert!(!maintain_search_index(&pool, &second.state).await.unwrap());
    }
    assert_eq!(index_names(&pool, "building").await, building);
    first.settle().await;

    assert!(!maintain_search_index(&pool, &second.state).await.unwrap());
    assert_eq!(index_names(&pool, "active").await, building);
    assert_eq!(second.search("stone").await, ["stone"]);
    first.clean_up().await;
    second.clean_up().await;
}

async fn postpone_build(engine: &Engine, author: IdentityId) -> String {
    create(&engine.pool, author, "stone", &document("Stone", "Text.")).await;
    engine.settle().await;
    rebuild_search_index(&engine.pool, &engine.state)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE article_search_indexes
         SET failures = 8, lease_expires_at = now() + interval '6 hours'
         WHERE state = 'building'",
    )
    .execute(&engine.pool)
    .await
    .unwrap();
    assert!(
        !maintain_search_index(&engine.pool, &engine.state)
            .await
            .unwrap()
    );
    index_names(&engine.pool, "building").await.remove(0)
}

#[sqlx::test(migrations = "../migrations")]
async fn gives_up_a_postponed_build_that_refuses_changes(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let postponed = postpone_build(&engine, author).await;
    let (status, _) = engine
        .send(
            Method::Put,
            &format!("{postponed}/_settings"),
            Some(json!({ "index.blocks.write": true })),
        )
        .await;
    assert_eq!(status.as_u16(), 200);
    create(&pool, author, "slate", &document("Slate", "Text.")).await;

    index_changed_articles(&pool, &engine.state)
        .await
        .unwrap_err();
    assert!(index_names(&pool, "building").await.is_empty());
    engine.index_changes().await;

    engine.refresh().await;
    assert_eq!(outbox_size(&pool).await, 0);
    assert_eq!(engine.search("slate").await, ["slate"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn builds_a_postponed_index_again_after_it_was_lost(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let lost = postpone_build(&engine, author).await;
    engine.send(Method::Delete, &lost, None).await;
    create(&pool, author, "slate", &document("Slate", "Text.")).await;

    index_changed_articles(&pool, &engine.state)
        .await
        .unwrap_err();
    engine.settle().await;

    assert_eq!(outbox_size(&pool).await, 0);
    assert_ne!(index_names(&pool, "active").await, [lost.as_str()]);
    assert!(index_names(&pool, "building").await.is_empty());
    assert_eq!(engine.search("slate").await, ["slate"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn finishes_a_postponed_build_once_the_active_index_is_lost(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let postponed = postpone_build(&engine, author).await;
    let lost = index_names(&pool, "active").await;
    engine.send(Method::Delete, &lost[0], None).await;

    engine.build_index().await;

    assert_eq!(index_names(&pool, "active").await, [postponed]);
    assert_eq!(engine.search("stone").await, ["stone"]);
    engine.clean_up().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn replaces_a_foreign_index_that_it_may_not_read(pool: PgPool) {
    let engine = Engine::new(&pool);
    let author = insert_author(&pool).await;
    let (status, _) = engine.send(Method::Get, "_foreign/_alias", None).await;
    assert!(status.is_client_error());
    assert_ne!(status.as_u16(), 404);
    sqlx::query(
        "INSERT INTO article_search_indexes (name, structure, state, lease_expires_at)
         VALUES ('_foreign', 'opensearch-2', 'active', now() - interval '1 hour')",
    )
    .execute(&pool)
    .await
    .unwrap();
    create(&pool, author, "stone", &document("Stone", "Text.")).await;

    engine.settle().await;

    assert_eq!(index_names(&pool, "retired").await, ["_foreign"]);
    assert_eq!(engine.search("stone").await, ["stone"]);
    assert_eq!(outbox_size(&pool).await, 0);
    engine.clean_up().await;
}

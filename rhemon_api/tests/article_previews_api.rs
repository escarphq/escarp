// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[allow(dead_code)]
#[path = "common/moderation.rs"]
mod moderation;

use std::{io::Cursor, net::SocketAddr, ops::Deref, sync::Arc, time::Duration};

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{
        Method, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE, COOKIE, ETAG, IF_NONE_MATCH},
    },
};
use http_body_util::BodyExt;
use moderation::{ApiResponse, Session, TestApp, licence, parse_id};
use rhemon_api::{
    app::build_router,
    articles::{PreviewRebuild, rebuild_article_previews},
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, DraftConfig, EmailVerificationConfig, MediaConfig, RegistrationConfig,
        SessionConfig,
    },
    document_reads::DocumentReads,
    media::{MediaState, MediaStorage, process_next_media},
    permissions::grant_administrator,
    redactions::{RedactionRegister, init_redaction_register, reapply_redactions},
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tempfile::TempDir;
use tower::ServiceExt;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const UNLIMITED_REQUESTS: u32 = 1_000;
const REGISTER_TIMEOUT: Duration = Duration::from_secs(3600);
const CSRF_HEADER: &str = "x-csrf-token";
const PREVIEWS: &str = "/api/v1/articles?include=preview";
const MAX_EXCERPT_CHARACTERS: usize = 200;
const SECRET: &str = "Secret sentence about a private person.";
const VISIBLE: &str = "Visible closing paragraph.";
const RACE_ROUNDS: usize = 6;
const PUBLISHED_WHILE_READING: usize = 8;

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";
const FIGURE: &str = "00000000-0000-7000-8000-000000000005";
const OUTRO: &str = "00000000-0000-7000-8000-000000000006";
const CLOSING: &str = "00000000-0000-7000-8000-000000000007";

const REPLACED_ON_RESTORE: [&str; 7] = [
    "redaction_markers",
    "redacted_elements",
    "redaction_revisions",
    "redactions",
    "redaction_register_outbox",
    "redaction_outstanding",
    "article_previews",
];
const UPDATED_ON_RESTORE: [&str; 2] = ["article_revisions", "articles"];

fn article_document(children: Vec<(&str, Value)>) -> Value {
    let mut order = vec![json!(HEADING)];
    let mut nodes = json!({
        HEADING: { "type": "heading", "content": [{ "type": "text", "text": "Rhemon" }] }
    });
    for (id, node) in children {
        order.push(json!(id));
        nodes[id] = node;
    }
    nodes[ROOT] = json!({ "type": "article", "children": order });
    json!({ "schema": 1, "root": ROOT, "nodes": nodes })
}

fn paragraph(block: &str, text: &str) -> Value {
    json!({
        "type": "text",
        "blocks": [{
            "type": "paragraph",
            "id": block,
            "content": [{ "type": "text", "text": text }]
        }]
    })
}

fn figure(media: Uuid) -> Value {
    json!({
        "type": "figure",
        "media": media,
        "alt": "A river map",
        "crop": { "x": 0.1, "y": 0.2, "width": 0.5, "height": 0.25 },
        "fit": "contain"
    })
}

fn text_document(text: &str) -> Value {
    article_document(vec![(INTRO, paragraph(PARAGRAPH, text))])
}

fn illustrated_document(media: Uuid, text: &str) -> Value {
    article_document(vec![
        (FIGURE, figure(media)),
        (INTRO, paragraph(PARAGRAPH, text)),
    ])
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([
            u8::try_from(x % 256).unwrap(),
            u8::try_from(y % 256).unwrap(),
            128,
        ])
    });
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

fn unique_slug() -> String {
    format!("article-{}", Uuid::now_v7().simple())
}

#[track_caller]
fn expect_success(response: ApiResponse) -> ApiResponse {
    assert!(response.status.is_success(), "{}", response.body);
    response
}

fn entry_of(list: &ApiResponse, article: Uuid) -> Value {
    list.body["articles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| parse_id(&entry["id"]) == article)
        .unwrap_or_else(|| panic!("{article} is not listed: {}", list.body))
        .clone()
}

struct PreviewApp {
    app: TestApp,
    media: Arc<MediaState>,
    register: Arc<RedactionRegister>,
    _media_directory: TempDir,
    _register_directory: TempDir,
}

impl Deref for PreviewApp {
    type Target = TestApp;

    fn deref(&self) -> &TestApp {
        &self.app
    }
}

impl PreviewApp {
    fn new(pool: PgPool) -> Self {
        let sessions = SessionConfig {
            login_rate_limit_requests: UNLIMITED_REQUESTS,
            login_identifier_limit: UNLIMITED_REQUESTS,
            ..SessionConfig::default()
        };
        let articles = ArticleConfig {
            creation_limit: UNLIMITED_REQUESTS,
            publish_limit: UNLIMITED_REQUESTS,
            ..ArticleConfig::default()
        };
        let media_directory = TempDir::new().unwrap();
        let storage = MediaStorage::local(media_directory.path()).unwrap();
        let media = Arc::new(MediaState::new(storage, &MediaConfig::default()));
        let register_directory = TempDir::new().unwrap();
        let register = Arc::new(
            RedactionRegister::local(register_directory.path(), REGISTER_TIMEOUT).unwrap(),
        );
        let state = AppState::new(
            pool.clone(),
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &sessions,
            &articles,
            TrustedProxies::default(),
            None,
        )
        .with_drafts(&DraftConfig::default())
        .with_media(Arc::clone(&media))
        .with_redaction_register(Arc::clone(&register));
        Self {
            app: TestApp {
                router: build_router(state),
                pool,
            },
            media,
            register,
            _media_directory: media_directory,
            _register_directory: register_directory,
        }
    }

    async fn dispatch(&self, mut request: Request<Body>) -> ApiResponse {
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        ApiResponse {
            status,
            headers,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }

    async fn sign_in_administrator(&self, username: &str) -> Session {
        let session = self.sign_in(username).await;
        grant_administrator(&self.pool, username).await.unwrap();
        session
    }

    async fn create(&self, author: &Session, document: Value) -> (Uuid, Uuid) {
        self.create_in(author, "en", "Create", document).await
    }

    async fn create_in(
        &self,
        author: &Session,
        language: &str,
        summary: &str,
        document: Value,
    ) -> (Uuid, Uuid) {
        let body = json!({
            "slug": unique_slug(),
            "language": language,
            "summary": summary,
            "document": document,
            "licence": licence()
        });
        let created = self
            .write(Method::POST, "/api/v1/articles", author, body)
            .await
            .expect(StatusCode::CREATED);
        (
            parse_id(&created.body["id"]),
            parse_id(&created.body["revision"]["id"]),
        )
    }

    async fn publish(
        &self,
        author: &Session,
        article: Uuid,
        base: Uuid,
        summary: &str,
        document: Value,
    ) -> ApiResponse {
        let body = json!({
            "base_revision_id": base,
            "summary": summary,
            "document": document,
            "licence": licence()
        });
        self.write(
            Method::POST,
            &format!("/api/v1/articles/{article}/revisions"),
            author,
            body,
        )
        .await
    }

    async fn publish_text(&self, author: &Session, article: Uuid, base: Uuid, text: &str) -> Uuid {
        let published = self
            .publish(author, article, base, "Edit", text_document(text))
            .await
            .expect(StatusCode::CREATED);
        parse_id(&published.body["revision"]["id"])
    }

    async fn list(&self, path: &str) -> ApiResponse {
        self.read(path, None).await.expect(StatusCode::OK)
    }

    async fn preview_of(&self, article: Uuid) -> Value {
        entry_of(&self.list(PREVIEWS).await, article)["preview"].clone()
    }

    async fn excerpt_of(&self, article: Uuid) -> String {
        let preview = self.preview_of(article).await;
        preview["excerpt"]
            .as_str()
            .unwrap_or_else(|| panic!("no excerpt: {preview}"))
            .to_owned()
    }

    async fn upload_released(&self, owner: &Session, width: u32, height: u32) -> Uuid {
        let csrf_token = self
            .read("/api/v1/auth/session", Some(owner))
            .await
            .expect(StatusCode::OK)
            .body["csrf_token"]
            .as_str()
            .unwrap()
            .to_owned();
        let data = png(width, height);
        let request = Request::post("/api/v1/media")
            .header(COOKIE, &owner.cookie)
            .header(CSRF_HEADER, csrf_token)
            .header(CONTENT_TYPE, "image/png")
            .header(CONTENT_LENGTH, data.len())
            .body(Body::from(data))
            .unwrap();
        let uploaded = self.dispatch(request).await.expect(StatusCode::ACCEPTED);
        let media = parse_id(&uploaded.body["media"]["id"]);
        while process_next_media(&self.pool, &self.media).await.unwrap() {}
        let attribution = json!({
            "license": "CC-BY-4.0",
            "creator": "Ada Lovelace",
            "description": "A hand-drawn map of the river"
        });
        self.write(
            Method::PATCH,
            &format!("/api/v1/media/{media}"),
            owner,
            attribution,
        )
        .await
        .expect(StatusCode::OK);
        self.write(
            Method::POST,
            &format!("/api/v1/media/{media}/release"),
            owner,
            Value::Null,
        )
        .await
        .expect(StatusCode::OK);
        media
    }

    async fn redact(&self, administrator: &Session, article: Uuid, targets: Value) -> Value {
        let mut request = json!({
            "id": Uuid::now_v7(),
            "category": "privacy",
            "case_reference": "T-2027-004",
            "dry_run": true,
            "subject": { "type": "article", "id": article },
            "targets": targets
        });
        let path = "/api/v1/redactions";
        let dry_run = self
            .write(Method::POST, path, administrator, request.clone())
            .await
            .expect(StatusCode::OK);
        request["dry_run"] = json!(false);
        request["confirm_irreversible"] = json!(true);
        request["dry_run_digest"] = dry_run.body["dry_run_digest"].clone();
        let executed = self
            .write(Method::POST, path, administrator, request)
            .await
            .expect(StatusCode::CREATED);
        assert_eq!(executed.body["register"], "written", "{}", executed.body);
        executed.body
    }

    async fn bump_search_version(&self, article: Uuid) {
        sqlx::query(
            "UPDATE articles SET search_version = nextval('article_search_version_seq')
             WHERE id = $1",
        )
        .bind(article)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn search_version(&self, article: Uuid) -> i64 {
        sqlx::query_scalar("SELECT search_version FROM articles WHERE id = $1")
            .bind(article)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn head_of(&self, article: Uuid) -> Uuid {
        sqlx::query_scalar("SELECT head_revision_id FROM articles WHERE id = $1")
            .bind(article)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn stored_preview_revision(&self, article: Uuid) -> Option<Uuid> {
        sqlx::query_scalar("SELECT revision_id FROM article_previews WHERE article_id = $1")
            .bind(article)
            .fetch_optional(&self.pool)
            .await
            .unwrap()
    }

    async fn count(&self, table: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn rebuild(&self) -> PreviewRebuild {
        rebuild_article_previews(&self.pool).await.unwrap()
    }

    async fn snapshot(&self) {
        for table in REPLACED_ON_RESTORE.iter().chain(&UPDATED_ON_RESTORE) {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "CREATE TABLE backup_{table} AS TABLE {table}"
            )))
            .execute(&self.pool)
            .await
            .unwrap();
        }
    }

    async fn restore_snapshot(&self) {
        let mut connection = self.pool.acquire().await.unwrap();
        let mut statements = vec!["SET session_replication_role = replica".to_owned()];
        for table in REPLACED_ON_RESTORE {
            statements.push(format!("DELETE FROM {table}"));
            statements.push(format!("INSERT INTO {table} SELECT * FROM backup_{table}"));
        }
        statements.push(
            "UPDATE article_revisions AS r SET document = b.document, summary = b.summary,
                 summary_redacted = b.summary_redacted, redacted_at = b.redacted_at
             FROM backup_article_revisions AS b WHERE b.id = r.id"
                .to_owned(),
        );
        statements.push(
            "UPDATE articles AS a SET title = b.title, title_redacted = b.title_redacted,
                 head_revision_id = b.head_revision_id, search_version = b.search_version
             FROM backup_articles AS b WHERE b.id = a.id"
                .to_owned(),
        );
        statements.push("SET session_replication_role = DEFAULT".to_owned());
        for statement in statements {
            sqlx::query(sqlx::AssertSqlSafe(statement))
                .execute(&mut *connection)
                .await
                .unwrap();
        }
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn adds_previews_only_when_they_are_requested(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let jane = app.sign_in("jane").await;
    let (article, _) = app
        .create(&jane, text_document("  Rivers   carry   water.  "))
        .await;

    let plain = app.list("/api/v1/articles").await;
    let entry = entry_of(&plain, article);
    assert!(entry.get("preview").is_none(), "{entry}");

    let listed = app.list(PREVIEWS).await;
    let preview = &entry_of(&listed, article)["preview"];
    assert_eq!(
        preview,
        &json!({ "excerpt": "Rivers carry water.", "excerpt_truncated": false, "image": null })
    );
    assert_eq!(listed.headers[CACHE_CONTROL], plain.headers[CACHE_CONTROL]);

    for include in ["other", "", "preview,image", "PREVIEW"] {
        app.read(&format!("/api/v1/articles?include={include}"), None)
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_query");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn leaves_out_missing_text_and_figures(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let jane = app.sign_in("jane").await;
    let (empty, _) = app.create(&jane, article_document(Vec::new())).await;
    let (blank, _) = app.create(&jane, text_document("   ")).await;
    let media = app.upload_released(&jane, 32, 16).await;
    let (pictured, _) = app
        .create(&jane, article_document(vec![(FIGURE, figure(media))]))
        .await;

    let listed = app.list(PREVIEWS).await;

    let nothing = json!({ "excerpt": null, "excerpt_truncated": false, "image": null });
    assert_eq!(entry_of(&listed, empty)["preview"], nothing);
    assert_eq!(entry_of(&listed, blank)["preview"], nothing);
    let pictured = &entry_of(&listed, pictured)["preview"];
    assert!(pictured["excerpt"].is_null(), "{pictured}");
    assert_eq!(pictured["excerpt_truncated"], false);
    assert_eq!(pictured["image"]["media_id"], media.to_string());
}

#[sqlx::test(migrations = "../migrations")]
async fn truncates_long_excerpts_at_a_word_boundary(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let jane = app.sign_in("jane").await;
    let words = [
        "river",
        "delta",
        "estuary",
        "meander",
        "floodplain",
        "tributary",
        "watershed",
    ];
    let long: Vec<&str> = words.iter().cycle().take(80).copied().collect();
    let long = long.join(" ");
    let (article, _) = app.create(&jane, text_document(&long)).await;
    let exact = "x".repeat(MAX_EXCERPT_CHARACTERS);
    let (exact_article, _) = app.create(&jane, text_document(&exact)).await;

    let preview = app.preview_of(article).await;

    assert_eq!(preview["excerpt_truncated"], true);
    let excerpt = preview["excerpt"].as_str().unwrap();
    assert!(
        excerpt.chars().count() <= MAX_EXCERPT_CHARACTERS,
        "{excerpt}"
    );
    assert!(
        excerpt.chars().count() > MAX_EXCERPT_CHARACTERS / 2,
        "{excerpt}"
    );
    assert!(long.starts_with(excerpt), "{excerpt}");
    assert!(long[excerpt.len()..].starts_with(' '), "{excerpt}");
    assert!(
        words.iter().any(|word| excerpt.ends_with(word)),
        "{excerpt}"
    );

    let whole = app.preview_of(exact_article).await;
    assert_eq!(whole["excerpt"], exact.as_str());
    assert_eq!(whole["excerpt_truncated"], false);
}

#[sqlx::test(migrations = "../migrations")]
async fn changes_the_entity_tag_when_a_preview_changes(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let jane = app.sign_in("jane").await;
    let (article, _) = app.create(&jane, text_document("Rivers flow.")).await;
    let plain_before = app.list("/api/v1/articles").await;
    let before = app.list(PREVIEWS).await;
    let revalidate = |etag: &axum::http::HeaderValue| {
        Request::get(PREVIEWS)
            .header(IF_NONE_MATCH, etag)
            .body(Body::empty())
            .unwrap()
    };
    let unchanged = app.dispatch(revalidate(&before.headers[ETAG])).await;
    assert_eq!(unchanged.status, StatusCode::NOT_MODIFIED);

    app.bump_search_version(article).await;

    let plain_after = app.list("/api/v1/articles").await;
    assert_eq!(plain_before.headers[ETAG], plain_after.headers[ETAG]);
    let after = app.list(PREVIEWS).await;
    assert!(entry_of(&after, article)["preview"].is_null());
    assert_ne!(before.headers[ETAG], after.headers[ETAG]);
    let changed = app.dispatch(revalidate(&before.headers[ETAG])).await;
    assert_eq!(changed.status, StatusCode::OK);
    assert_eq!(changed.headers[ETAG], after.headers[ETAG]);
}

#[sqlx::test(migrations = "../migrations")]
async fn shows_a_published_figure_until_its_media_is_removed(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let jane = app.sign_in("jane").await;
    let moderator = app.sign_in_administrator("omar").await;
    let media = app.upload_released(&jane, 64, 48).await;
    let (article, _) = app
        .create(
            &jane,
            illustrated_document(media, "A river crosses the plain."),
        )
        .await;
    let decorative = json!({
        "type": "figure",
        "media": media,
        "alt": "",
        "decorative": true
    });
    let (decorated, _) = app
        .create(
            &jane,
            article_document(vec![
                (FIGURE, decorative),
                (INTRO, paragraph(PARAGRAPH, "Decorated.")),
            ]),
        )
        .await;
    let metadata = app
        .read(&format!("/api/v1/media/{media}"), None)
        .await
        .expect(StatusCode::OK);

    let listed = app.list(PREVIEWS).await;

    let preview = &entry_of(&listed, article)["preview"];
    assert_eq!(preview["excerpt"], "A river crosses the plain.");
    let image = &preview["image"];
    assert_eq!(image["media_id"], media.to_string());
    assert_eq!(image["alt"], "A river map");
    assert_eq!(
        image["crop"],
        json!({ "x": 0.1, "y": 0.2, "width": 0.5, "height": 0.25 })
    );
    assert_eq!(image["fit"], "contain");
    assert_eq!(
        (image["width"].as_u64(), image["height"].as_u64()),
        (Some(64), Some(48))
    );
    let variants = image["variants"].as_array().unwrap();
    assert!(!variants.is_empty());
    let prefix = format!("/api/v1/media/{media}/variants/");
    for variant in variants {
        let url = variant["url"].as_str().unwrap();
        assert!(url.starts_with(&prefix), "{url}");
    }
    assert_eq!(image["variants"], metadata.body["media"]["variants"]);
    assert_eq!(image["attribution"], metadata.body["media"]["attribution"]);
    assert_eq!(image["attribution"]["creator"], "Ada Lovelace");
    assert_eq!(image["attribution"]["license"], "CC-BY-4.0");
    let decorated = &entry_of(&listed, decorated)["preview"]["image"];
    assert_eq!(decorated["alt"], "");
    assert!(decorated["crop"].is_null() && decorated["fit"].is_null());

    app.write(
        Method::POST,
        &format!("/api/v1/media/{media}/removal"),
        &moderator,
        json!({ "reason": "privacy" }),
    )
    .await
    .expect(StatusCode::NO_CONTENT);

    let removed = app.preview_of(article).await;
    assert!(removed["image"].is_null(), "{removed}");
    assert_eq!(removed["excerpt"], "A river crosses the plain.");
}

#[sqlx::test(migrations = "../migrations")]
async fn follows_new_restored_and_reverted_revisions(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let jane = app.sign_in("jane").await;
    let (article, first) = app.create(&jane, text_document("First body.")).await;
    assert_eq!(app.excerpt_of(article).await, "First body.");

    let second = app
        .publish_text(&jane, article, first, "Second body.")
        .await;
    assert_eq!(app.excerpt_of(article).await, "Second body.");

    let restored = expect_success(
        app.write(
            Method::POST,
            &format!("/api/v1/articles/{article}/revisions/{first}/restore"),
            &jane,
            json!({ "base_revision_id": second, "licence": licence() }),
        )
        .await,
    );
    let restored = parse_id(&restored.body["revision"]["id"]);
    assert_eq!(app.excerpt_of(article).await, "First body.");

    let third = app
        .publish_text(&jane, article, restored, "Third body.")
        .await;
    assert_eq!(app.excerpt_of(article).await, "Third body.");
    let reverted = expect_success(
        app.write(
            Method::POST,
            &format!("/api/v1/articles/{article}/revisions/{third}/revert"),
            &jane,
            json!({ "base_revision_id": third, "licence": licence() }),
        )
        .await,
    );
    assert_eq!(app.excerpt_of(article).await, "First body.");
    assert_eq!(
        app.stored_preview_revision(article).await,
        Some(parse_id(&reverted.body["revision"]["id"]))
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_drafts_out_of_previews_until_they_are_published(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let jane = app.sign_in("jane").await;
    let (article, revision) = app.create(&jane, text_document("Public body.")).await;
    let draft = app
        .prepare_draft(
            &jane,
            json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": revision,
                "document": text_document(SECRET)
            }),
        )
        .await;
    app.write(
        Method::POST,
        "/api/v1/drafts",
        &jane,
        json!({ "kind": "article", "document": text_document(SECRET) }),
    )
    .await
    .expect(StatusCode::CREATED);

    let listed = app.list(PREVIEWS).await;
    assert!(
        !listed.body.to_string().contains("Secret"),
        "{}",
        listed.body
    );
    assert_eq!(
        entry_of(&listed, article)["preview"]["excerpt"],
        "Public body."
    );
    assert_eq!(app.rebuild().await, PreviewRebuild::default());
    let listed = app.list(PREVIEWS).await;
    assert!(
        !listed.body.to_string().contains("Secret"),
        "{}",
        listed.body
    );

    let (method, path, body) = draft;
    expect_success(app.write(method, &path, &jane, body).await);

    assert_eq!(app.excerpt_of(article).await, SECRET);
}

#[sqlx::test(migrations = "../migrations")]
async fn gives_translations_their_own_preview(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let jane = app.sign_in("jane").await;
    let (source, revision) = app.create(&jane, text_document("English body.")).await;
    let created = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            json!({
                "kind": "article",
                "translation_source_revision_id": revision,
                "language": "de",
                "slug": unique_slug(),
                "document": text_document("Deutscher Text.")
            }),
        )
        .await
        .expect(StatusCode::CREATED);
    let draft = parse_id(&created.body["draft"]["id"]);
    let published = app
        .write(
            Method::POST,
            &format!("/api/v1/drafts/{draft}/publish"),
            &jane,
            json!({ "version": 1, "summary": "Translate", "licence": licence() }),
        )
        .await
        .expect(StatusCode::CREATED);
    let translation = parse_id(&published.body["id"]);

    let listed = app.list(PREVIEWS).await;
    assert_eq!(
        entry_of(&listed, source)["preview"]["excerpt"],
        "English body."
    );
    let translated = entry_of(&listed, translation);
    assert_eq!(translated["language"], "de");
    assert_eq!(translated["preview"]["excerpt"], "Deutscher Text.");
    let german = app.list(&format!("{PREVIEWS}&language=de")).await;
    let articles = german.body["articles"].as_array().unwrap();
    assert_eq!(articles.len(), 1, "{}", german.body);
    assert_eq!(articles[0]["preview"]["excerpt"], "Deutscher Text.");
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_preview_when_the_language_changes(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let jane = app.sign_in("jane").await;
    let media = app.upload_released(&jane, 32, 32).await;
    let (article, _) = app
        .create(&jane, illustrated_document(media, "Une rivière."))
        .await;
    let before = app.preview_of(article).await;
    let version = app.search_version(article).await;

    expect_success(
        app.write(
            Method::PUT,
            &format!("/api/v1/articles/{article}/language"),
            &jane,
            json!({ "language": "fr", "expected_language": "en" }),
        )
        .await,
    );

    assert!(app.search_version(article).await > version);
    let listed = app.list(PREVIEWS).await;
    let entry = entry_of(&listed, article);
    assert_eq!(entry["language"], "fr");
    assert!(!before.is_null());
    assert_eq!(entry["preview"], before);
    assert_eq!(app.rebuild().await, PreviewRebuild::default());
}

#[sqlx::test(migrations = "../migrations")]
async fn recomputes_the_preview_when_the_excerpt_is_redacted(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let admin = app.sign_in_administrator("ruth").await;
    let (article, head) = app
        .create(
            &admin,
            article_document(vec![
                (INTRO, paragraph(PARAGRAPH, SECRET)),
                (OUTRO, paragraph(CLOSING, VISIBLE)),
            ]),
        )
        .await;
    assert_eq!(app.excerpt_of(article).await, SECRET);
    let version = app.search_version(article).await;

    app.redact(
        &admin,
        article,
        json!({ "revisions": [head], "elements": [PARAGRAPH] }),
    )
    .await;

    assert!(app.search_version(article).await > version);
    let listed = app.list(PREVIEWS).await;
    assert!(
        !listed.body.to_string().contains("Secret"),
        "{}",
        listed.body
    );
    let preview = &entry_of(&listed, article)["preview"];
    assert_eq!(preview["excerpt"], VISIBLE, "{preview}");
    assert_eq!(app.stored_preview_revision(article).await, Some(head));
    assert_eq!(app.rebuild().await, PreviewRebuild::default());
}

#[sqlx::test(migrations = "../migrations")]
async fn drops_the_image_when_the_figure_is_redacted(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let admin = app.sign_in_administrator("ruth").await;
    let media = app.upload_released(&admin, 32, 32).await;
    let (article, head) = app
        .create(&admin, illustrated_document(media, VISIBLE))
        .await;
    assert_eq!(
        app.preview_of(article).await["image"]["media_id"],
        media.to_string()
    );

    app.redact(
        &admin,
        article,
        json!({ "revisions": [head], "elements": [FIGURE] }),
    )
    .await;

    let preview = app.preview_of(article).await;
    assert!(preview["image"].is_null(), "{preview}");
    assert_eq!(preview["excerpt"], VISIBLE);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_preview_when_only_a_summary_is_redacted(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let admin = app.sign_in_administrator("ruth").await;
    let media = app.upload_released(&admin, 32, 32).await;
    let (article, first) = app
        .create(&admin, illustrated_document(media, "First body."))
        .await;
    let head = expect_success(
        app.publish(
            &admin,
            article,
            first,
            "Private summary",
            illustrated_document(media, VISIBLE),
        )
        .await,
    );
    let head = parse_id(&head.body["revision"]["id"]);
    let before = app.preview_of(article).await;

    app.redact(&admin, article, json!({ "summaries": [head, first] }))
        .await;

    let listed = app.list(PREVIEWS).await;
    let entry = entry_of(&listed, article);
    assert_eq!(entry["revision"]["summary"], "");
    assert!(!before["image"].is_null());
    assert_eq!(entry["preview"], before);
    assert_eq!(app.rebuild().await, PreviewRebuild::default());
}

#[sqlx::test(migrations = "../migrations")]
async fn recomputes_the_preview_when_a_redaction_is_reapplied(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let admin = app.sign_in_administrator("ruth").await;
    let (article, head) = app
        .create(
            &admin,
            article_document(vec![
                (INTRO, paragraph(PARAGRAPH, SECRET)),
                (OUTRO, paragraph(CLOSING, VISIBLE)),
            ]),
        )
        .await;
    init_redaction_register(&app.pool, Some(&app.register), Some("ruth"), true)
        .await
        .unwrap();
    app.snapshot().await;
    app.redact(
        &admin,
        article,
        json!({ "revisions": [head], "elements": [PARAGRAPH] }),
    )
    .await;
    app.restore_snapshot().await;
    assert_eq!(app.excerpt_of(article).await, SECRET);

    let report = reapply_redactions(
        &app.pool,
        &app.register,
        &DocumentReads::default(),
        Some("ruth"),
    )
    .await
    .unwrap();

    assert_eq!(report.entries.len(), 1, "{report}");
    let listed = app.list(PREVIEWS).await;
    assert!(
        !listed.body.to_string().contains("Secret"),
        "{}",
        listed.body
    );
    assert_eq!(entry_of(&listed, article)["preview"]["excerpt"], VISIBLE);
    assert_eq!(app.stored_preview_revision(article).await, Some(head));
    assert_eq!(app.rebuild().await, PreviewRebuild::default());
}

#[sqlx::test(migrations = "../migrations")]
async fn rebuilds_stale_and_missing_previews_without_side_effects(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let jane = app.sign_in("jane").await;
    let media = app.upload_released(&jane, 32, 32).await;
    let (article, _) = app
        .create(&jane, illustrated_document(media, "Rivers flow."))
        .await;
    let (other, _) = app.create(&jane, text_document("Lakes rest.")).await;
    let expected = app.preview_of(article).await;
    let revisions = app.count("article_revisions").await;
    let audit_entries = app.count("audit_log_entries").await;
    let changes = app.list("/api/v1/changes").await.body;
    assert_eq!(app.rebuild().await, PreviewRebuild::default());

    app.bump_search_version(article).await;
    assert!(app.preview_of(article).await.is_null());
    assert_eq!(app.excerpt_of(other).await, "Lakes rest.");

    let rebuilt = app.rebuild().await;
    assert_eq!(
        rebuilt,
        PreviewRebuild {
            updated: 1,
            unreadable: 0
        }
    );
    assert_eq!(app.preview_of(article).await, expected);
    assert_eq!(app.rebuild().await.updated, 0);

    sqlx::query("DELETE FROM article_previews")
        .execute(&app.pool)
        .await
        .unwrap();
    let listed = app.list(PREVIEWS).await;
    assert!(entry_of(&listed, article)["preview"].is_null());
    assert!(entry_of(&listed, other)["preview"].is_null());
    assert_eq!(app.rebuild().await.updated, 2);
    assert_eq!(app.preview_of(article).await, expected);
    assert_eq!(app.excerpt_of(other).await, "Lakes rest.");
    assert_eq!(app.rebuild().await.updated, 0);

    assert_eq!(app.count("article_revisions").await, revisions);
    assert_eq!(app.count("audit_log_entries").await, audit_entries);
    assert_eq!(app.list("/api/v1/changes").await.body, changes);
}

#[sqlx::test(migrations = "../migrations")]
async fn ends_with_the_preview_of_the_head_when_publishing_races_a_rebuild(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let alice = app.sign_in("alice").await;
    let bob = app.sign_in("bob").await;
    let (article, mut base) = app.create(&alice, text_document("Round 0.")).await;

    for round in 1..=RACE_ROUNDS {
        app.bump_search_version(article).await;
        let (first, second, rebuilt) = tokio::join!(
            app.publish(
                &alice,
                article,
                base,
                "Edit",
                text_document(&format!("Round {round} by alice.")),
            ),
            app.publish(
                &bob,
                article,
                base,
                "Edit",
                text_document(&format!("Round {round} by bob.")),
            ),
            rebuild_article_previews(&app.pool),
        );
        rebuilt.unwrap();
        let (winner, loser, author) = if first.status == StatusCode::CREATED {
            (first, second, "alice")
        } else {
            (second, first, "bob")
        };
        let winner = winner.expect(StatusCode::CREATED);
        loser.expect_error(StatusCode::CONFLICT, "revision_conflict");
        base = parse_id(&winner.body["revision"]["id"]);

        assert_eq!(app.head_of(article).await, base);
        assert_eq!(app.stored_preview_revision(article).await, Some(base));
        assert_eq!(
            app.excerpt_of(article).await,
            format!("Round {round} by {author}.")
        );
    }
    assert_eq!(app.rebuild().await, PreviewRebuild::default());
}

#[sqlx::test(migrations = "../migrations")]
async fn never_serves_the_excerpt_of_another_revision_while_publishing(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let jane = app.sign_in("jane").await;
    let (article, base) = app
        .create_in(&jane, "en", "Edit 0", text_document("Body 0."))
        .await;
    let publisher = {
        let app = app.app.clone();
        let jane = jane.clone();
        tokio::spawn(async move {
            let mut base = base;
            for round in 1..=PUBLISHED_WHILE_READING {
                let body = json!({
                    "base_revision_id": base,
                    "summary": format!("Edit {round}"),
                    "document": text_document(&format!("Body {round}.")),
                    "licence": licence()
                });
                let published = app
                    .write(
                        Method::POST,
                        &format!("/api/v1/articles/{article}/revisions"),
                        &jane,
                        body,
                    )
                    .await
                    .expect(StatusCode::CREATED);
                base = parse_id(&published.body["revision"]["id"]);
            }
        })
    };

    let mut reads = 0;
    let mut previews = 0;
    while !publisher.is_finished() || reads == 0 {
        let listed = app.list(PREVIEWS).await;
        let entry = entry_of(&listed, article);
        reads += 1;
        if entry["preview"].is_null() {
            continue;
        }
        previews += 1;
        let round = entry["revision"]["summary"]
            .as_str()
            .unwrap()
            .strip_prefix("Edit ")
            .unwrap();
        assert_eq!(
            entry["preview"]["excerpt"],
            format!("Body {round}."),
            "{entry}"
        );
    }
    publisher.await.unwrap();

    assert!(previews > 0, "{reads} reads");
    assert_eq!(
        app.excerpt_of(article).await,
        format!("Body {PUBLISHED_WHILE_READING}.")
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_stacked_combining_marks(pool: PgPool) {
    let app = PreviewApp::new(pool);
    let jane = app.sign_in("jane").await;
    let stacked = format!("a{} rest of the sentence", "\u{301}".repeat(1500));
    let (article, _) = app.create(&jane, text_document(&stacked)).await;

    let preview = app.preview_of(article).await;

    assert_eq!(preview["excerpt_truncated"], true);
    let excerpt = preview["excerpt"].as_str().unwrap();
    assert_eq!(excerpt.chars().count(), 1000);
    assert!(stacked.starts_with(excerpt));
}

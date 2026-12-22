// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[path = "common/undetermined_articles.rs"]
mod undetermined_articles;

use std::{net::SocketAddr, num::NonZeroUsize, sync::Arc, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, ETAG, IF_NONE_MATCH, SET_COOKIE},
    },
};
use http_body_util::BodyExt;
use rhemon_api::{
    accounts::{
        EmailVerificationLimits, IdentityId, PasswordHasher, RecipientHashKey, Registration,
        confirm_email_verification, issue_email_verification, register_user,
    },
    app::build_router,
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, DraftConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig,
    },
    permissions::grant_administrator,
    redactions::RedactionRegister,
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use undetermined_articles::insert_undetermined_article;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const PASSWORD: &str = "correct horse battery staple";
const UNLIMITED_REQUESTS: u32 = 1_000;
const CSRF_HEADER: &str = "x-csrf-token";
const VALIDITY: Duration = Duration::from_secs(3600);

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";

fn document(title: &str) -> Value {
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
                    "content": [{ "type": "text", "text": "Public text." }]
                }]
            }
        }
    })
}

struct Session {
    user_id: IdentityId,
    cookie: String,
    csrf_token: String,
}

struct ApiResponse {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
}

impl ApiResponse {
    fn error_code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap()
    }

    fn id(&self) -> &str {
        self.body["id"].as_str().unwrap()
    }

    fn revision_id(&self) -> &str {
        self.body["revision"]["id"].as_str().unwrap()
    }

    fn changes(&self) -> &Vec<Value> {
        self.body["changes"].as_array().unwrap()
    }

    fn kinds(&self) -> Vec<&str> {
        self.changes()
            .iter()
            .map(|change| change["kind"].as_str().unwrap())
            .collect()
    }

    fn ids(&self) -> Vec<String> {
        self.changes()
            .iter()
            .map(|change| change["id"].as_str().unwrap().to_owned())
            .collect()
    }
}

fn uuid(id: &str) -> Uuid {
    Uuid::parse_str(id).unwrap()
}

fn confirm_licence(path: &str, body: &Value) -> Value {
    let publishes = path == "/api/v1/articles"
        || path.ends_with("/revisions")
        || path.ends_with("/restore")
        || path.ends_with("/revert")
        || path.ends_with("/publish");
    let mut body = body.clone();
    if publishes {
        body["licence"] = json!({
            "key": rhemon_api::licences::CURRENT_LICENCE_KEY,
            "terms_version": rhemon_api::licences::CURRENT_TERMS_VERSION
        });
    }
    body
}

struct TestApp {
    router: Router,
    pool: PgPool,
    _register_directory: tempfile::TempDir,
}

impl TestApp {
    fn new(pool: PgPool) -> Self {
        let sessions = SessionConfig {
            login_rate_limit_requests: UNLIMITED_REQUESTS,
            login_identifier_limit: UNLIMITED_REQUESTS,
            ..SessionConfig::default()
        };
        let register_directory = tempfile::tempdir().unwrap();
        let register = RedactionRegister::local(register_directory.path(), VALIDITY).unwrap();
        let state = AppState::new(
            pool.clone(),
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &sessions,
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        )
        .with_drafts(&DraftConfig::default())
        .with_redaction_register(Arc::new(register));
        Self {
            router: build_router(state),
            pool,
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
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        ApiResponse {
            status,
            headers,
            body,
        }
    }

    async fn write(
        &self,
        method: Method,
        path: &str,
        session: &Session,
        body: &Value,
        expected: StatusCode,
    ) -> ApiResponse {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(COOKIE, &session.cookie)
            .header(CSRF_HEADER, &session.csrf_token)
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(confirm_licence(path, body).to_string()))
            .unwrap();
        let response = self.dispatch(request).await;
        assert_eq!(response.status, expected, "{path}: {}", response.body);
        response
    }

    async fn read(&self, path: &str) -> ApiResponse {
        self.dispatch(Request::get(path).body(Body::empty()).unwrap())
            .await
    }

    async fn list(&self, path: &str) -> ApiResponse {
        let response = self.read(path).await;
        assert_eq!(response.status, StatusCode::OK, "{path}: {}", response.body);
        response
    }

    async fn changes(&self, query: &str) -> ApiResponse {
        self.list(&format!("/api/v1/changes{query}")).await
    }

    async fn contributions(&self, username: &str, query: &str) -> ApiResponse {
        self.list(&format!("/api/v1/users/{username}/contributions{query}"))
            .await
    }

    async fn register_account(&self, username: &str) -> IdentityId {
        let hasher = PasswordHasher::new(NonZeroUsize::new(4).unwrap(), 16, VALIDITY);
        let registration = Registration::parse(
            username,
            None,
            &format!("{username}@example.com"),
            PASSWORD.to_owned(),
        )
        .unwrap();
        register_user(&self.pool, &hasher, registration, VALIDITY)
            .await
            .unwrap()
    }

    async fn sign_in(&self, username: &str) -> Session {
        let user_id = self.register_account(username).await;
        let limits = EmailVerificationLimits {
            per_recipient: UNLIMITED_REQUESTS,
            per_account: UNLIMITED_REQUESTS,
            window: VALIDITY,
        };
        let key = RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap();
        let issued = issue_email_verification(&self.pool, user_id, &limits, &key, VALIDITY)
            .await
            .unwrap();
        confirm_email_verification(&self.pool, issued.token.as_str())
            .await
            .unwrap();
        let body = json!({ "identifier": username, "password": PASSWORD });
        let request = Request::post("/api/v1/auth/login")
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.dispatch(request).await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        let cookie = response.headers[SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        Session {
            user_id,
            cookie,
            csrf_token: response.body["csrf_token"].as_str().unwrap().to_owned(),
        }
    }

    async fn sign_in_administrator(&self, username: &str) -> Session {
        let session = self.sign_in(username).await;
        grant_administrator(&self.pool, username).await.unwrap();
        session
    }

    async fn create_article(&self, session: &Session, language: &str, slug: &str) -> ApiResponse {
        self.write(
            Method::POST,
            "/api/v1/articles",
            session,
            &json!({
                "slug": slug,
                "language": language,
                "summary": format!("Create {slug}"),
                "document": document(&format!("Title of {slug}"))
            }),
            StatusCode::CREATED,
        )
        .await
    }

    async fn edit(
        &self,
        session: &Session,
        article: &str,
        base: &str,
        title: &str,
        summary: &str,
    ) -> ApiResponse {
        self.write(
            Method::POST,
            &format!("/api/v1/articles/{article}/revisions"),
            session,
            &json!({
                "base_revision_id": base,
                "summary": summary,
                "document": document(title)
            }),
            StatusCode::CREATED,
        )
        .await
    }

    async fn restore(
        &self,
        session: &Session,
        article: &str,
        base: &str,
        revision: &str,
    ) -> ApiResponse {
        self.write(
            Method::POST,
            &format!("/api/v1/articles/{article}/revisions/{revision}/restore"),
            session,
            &json!({ "base_revision_id": base, "summary": "Restore" }),
            StatusCode::CREATED,
        )
        .await
    }

    async fn change_slug(
        &self,
        session: &Session,
        article: &str,
        language: &str,
        from: &str,
        to: &str,
    ) {
        self.write(
            Method::PUT,
            &format!("/api/v1/articles/{article}/slug"),
            session,
            &json!({
                "slug": to,
                "expected_slug": from,
                "expected_language": language,
                "reason": format!("Not {from}")
            }),
            StatusCode::NO_CONTENT,
        )
        .await;
    }

    async fn change_language(&self, session: &Session, article: &str, change: &Value) {
        self.write(
            Method::PUT,
            &format!("/api/v1/articles/{article}/language"),
            session,
            change,
            StatusCode::NO_CONTENT,
        )
        .await;
    }

    async fn change_text_kind(&self, session: &Session, article: &str, from: &str, to: &str) {
        self.write(
            Method::PUT,
            &format!("/api/v1/articles/{article}/text-kind"),
            session,
            &json!({ "text_kind": to, "expected_kind": from }),
            StatusCode::OK,
        )
        .await;
    }

    async fn link(&self, session: &Session, article: &str, other: &str) -> String {
        self.write(
            Method::PUT,
            &format!("/api/v1/articles/{article}/translation-group"),
            session,
            &json!({ "article_id": other }),
            StatusCode::OK,
        )
        .await
        .body["group_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn unlink(&self, session: &Session, article: &str, group: &str) {
        self.write(
            Method::DELETE,
            &format!("/api/v1/articles/{article}/translation-group?group_id={group}"),
            session,
            &Value::Null,
            StatusCode::NO_CONTENT,
        )
        .await;
    }

    async fn create_draft(&self, session: &Session, fields: Value) -> String {
        let mut body = json!({ "kind": "article" });
        body.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        self.write(
            Method::POST,
            "/api/v1/drafts",
            session,
            &body,
            StatusCode::CREATED,
        )
        .await
        .body["draft"]["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn translate(
        &self,
        session: &Session,
        source_revision: &str,
        language: &str,
        slug: &str,
    ) -> ApiResponse {
        let draft = self
            .create_draft(
                session,
                json!({
                    "translation_source_revision_id": source_revision,
                    "language": language,
                    "slug": slug,
                    "document": document(&format!("Title of {slug}"))
                }),
            )
            .await;
        self.write(
            Method::POST,
            &format!("/api/v1/drafts/{draft}/publish"),
            session,
            &json!({ "version": 1, "summary": "Translate" }),
            StatusCode::CREATED,
        )
        .await
    }

    async fn redact(&self, session: &Session, article: &str, targets: &Value) {
        let mut request = json!({
            "id": Uuid::now_v7(),
            "category": "privacy",
            "case_reference": "T-2027-004",
            "dry_run": true,
            "subject": { "type": "article", "id": article },
            "targets": targets
        });
        let preview = self
            .write(
                Method::POST,
                "/api/v1/redactions",
                session,
                &request,
                StatusCode::OK,
            )
            .await;
        request["dry_run"] = json!(false);
        request["confirm_irreversible"] = json!(true);
        request["dry_run_digest"] = preview.body["dry_run_digest"].clone();
        self.write(
            Method::POST,
            "/api/v1/redactions",
            session,
            &request,
            StatusCode::CREATED,
        )
        .await;
    }

    async fn address_id(&self, language: &str, slug: &str) -> Uuid {
        sqlx::query_scalar("SELECT id FROM article_addresses WHERE language = $1 AND slug = $2")
            .bind(language)
            .bind(slug)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn execute(&self, sql: &'static str, article: &str) {
        sqlx::query(sql)
            .bind(uuid(article))
            .execute(&self.pool)
            .await
            .unwrap();
    }

    async fn every_kind(&self, jane: &Session, john: &Session) -> [String; 3] {
        let source = self.create_article(jane, "en", "harbour").await;
        let edited = self
            .edit(
                john,
                source.id(),
                source.revision_id(),
                "Title of harbour",
                "Edit",
            )
            .await;
        self.restore(
            jane,
            source.id(),
            edited.revision_id(),
            source.revision_id(),
        )
        .await;
        let translation = self
            .translate(john, source.revision_id(), "de", "hafen")
            .await;
        let other = self.create_article(jane, "fr", "port").await;
        self.change_language(
            john,
            other.id(),
            &json!({ "language": "it", "expected_language": "fr" }),
        )
        .await;
        self.change_slug(jane, other.id(), "it", "port", "porto")
            .await;
        self.change_text_kind(john, other.id(), "article", "essay")
            .await;
        let group = self.link(jane, other.id(), source.id()).await;
        self.unlink(john, other.id(), &group).await;
        [source, translation, other].map(|article| article.id().to_owned())
    }

    async fn collect_pages(&self, path: &str, limit: usize) -> Vec<String> {
        let mut ids = Vec::new();
        let mut cursor = String::new();
        loop {
            let page = self.list(&format!("{path}?limit={limit}{cursor}")).await;
            ids.extend(page.ids());
            let Some(next) = page.body["next_cursor"].as_str() else {
                return ids;
            };
            assert_eq!(page.changes().len(), limit);
            assert_eq!(ids.last().unwrap(), next);
            cursor = format!("&cursor={next}");
        }
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_every_kind_of_change_once_with_its_details(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let [source, translation, other] = app.every_kind(&jane, &john).await;

    let page = app.changes("").await;

    assert_eq!(
        page.kinds(),
        [
            "translation_unlinked",
            "translation_linked",
            "text_kind_changed",
            "address_changed",
            "language_changed",
            "created",
            "translated",
            "restored",
            "edited",
            "created",
        ]
    );
    assert!(page.body["next_cursor"].is_null());
    let [
        unlinked,
        linked,
        text_kind,
        address,
        language,
        _,
        translated,
        restored,
        edited,
        created,
    ] = page.changes().as_slice()
    else {
        panic!("{}", page.body);
    };

    let actor_of = |session: &Session, username: &str| json!({ "id": session.user_id.as_uuid(), "username": username, "kind": "user" });
    let source_reference = json!({
        "id": source,
        "language": "en",
        "slug": "harbour",
        "title": "Title of harbour",
        "title_redacted": false,
        "text_kind": "article"
    });
    let other_reference = json!({
        "id": other,
        "language": "it",
        "slug": "porto",
        "title": "Title of port",
        "title_redacted": false,
        "text_kind": "essay"
    });
    assert_eq!(created["article"], source_reference);
    assert_eq!(created["actor"], actor_of(&jane, "jane"));
    assert!(created["created_at"].as_str().unwrap().ends_with('Z'));
    assert!(created["details"].is_null());
    assert_eq!(
        created["revision"],
        json!({
            "id": created["id"],
            "parent_id": null,
            "summary": "Create harbour",
            "summary_redacted": false,
            "redacted_at": null,
            "restored_from_revision_id": null,
            "reverted_revision_id": null,
            "translation_source": null
        })
    );
    assert_eq!(edited["actor"], actor_of(&john, "john"));
    assert_eq!(edited["revision"]["parent_id"], created["id"]);
    assert_eq!(restored["revision"]["parent_id"], edited["id"]);
    assert_eq!(
        restored["revision"]["restored_from_revision_id"],
        created["id"]
    );
    assert_eq!(translated["article"]["id"], translation);
    assert_eq!(
        translated["revision"]["translation_source"],
        json!({ "article_id": source, "revision_id": created["id"] })
    );
    assert!(language["revision"].is_null());
    assert_eq!(language["article"], other_reference);
    assert_eq!(
        language["details"],
        json!({
            "previous_language": "fr",
            "language": "it",
            "previous_slug": "port",
            "previous_slug_redacted": false,
            "slug": "port",
            "slug_redacted": false,
            "reason": null,
            "reason_redacted": false
        })
    );
    assert_eq!(address["details"]["previous_slug"], "port");
    assert_eq!(address["details"]["slug"], "porto");
    assert_eq!(address["details"]["reason"], "Not port");
    assert_eq!(
        text_kind["details"],
        json!({ "previous_text_kind": "article", "text_kind": "essay" })
    );
    assert_eq!(linked["article"], other_reference);
    assert_eq!(
        linked["details"],
        json!({ "linked_article": source_reference })
    );
    assert_eq!(unlinked["details"], json!({ "linked_article": null }));
    assert_eq!(unlinked["actor"], actor_of(&john, "john"));
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_reverts_as_their_own_kind(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app.create_article(&jane, "en", "harbour").await;
    let article = created.id();
    let edited = app
        .edit(&jane, article, created.revision_id(), "Port", "Rename")
        .await;
    let reverted = app
        .write(
            Method::POST,
            &format!(
                "/api/v1/articles/{article}/revisions/{}/revert",
                edited.revision_id()
            ),
            &jane,
            &json!({ "base_revision_id": edited.revision_id(), "summary": "Undo" }),
            StatusCode::CREATED,
        )
        .await;

    let page = app.changes("?kind=reverted").await;

    assert_eq!(page.ids(), [reverted.revision_id()]);
    let change = &page.changes()[0];
    assert_eq!(
        change["revision"]["reverted_revision_id"],
        edited.revision_id()
    );
    assert!(change["revision"]["restored_from_revision_id"].is_null());
    assert_eq!(
        app.changes("").await.kinds(),
        ["reverted", "edited", "created"]
    );
    assert_eq!(
        app.changes("?kind=edited").await.ids(),
        [edited.revision_id()]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn filters_changes_by_kind_and_current_language(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let [_, translation, other] = app.every_kind(&jane, &john).await;

    for kind in [
        "edited",
        "restored",
        "translated",
        "language_changed",
        "address_changed",
        "text_kind_changed",
        "translation_linked",
        "translation_unlinked",
    ] {
        assert_eq!(app.changes(&format!("?kind={kind}")).await.kinds(), [kind]);
    }
    assert_eq!(
        app.changes("?kind=created,text_kind_changed,created")
            .await
            .kinds(),
        ["text_kind_changed", "created", "created"]
    );

    let german = app.changes("?language=de").await;
    assert_eq!(german.kinds(), ["translated"]);
    assert_eq!(german.changes()[0]["article"]["id"], translation);
    let italian = app.changes("?language=IT").await;
    assert_eq!(italian.changes().len(), 6);
    assert!(
        italian
            .changes()
            .iter()
            .all(|change| change["article"]["id"] == other)
    );
    assert_eq!(
        app.changes("?language=it&kind=created,edited")
            .await
            .kinds(),
        ["created"]
    );
    assert!(app.changes("?language=fr").await.changes().is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn includes_language_variants_in_their_main_language(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.create_article(&jane, "de-AT", "topfen").await;
    app.create_article(&jane, "de", "quark").await;

    assert_eq!(app.changes("?language=de").await.changes().len(), 2);
    assert_eq!(app.changes("?language=de-AT").await.changes().len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_queries(pool: PgPool) {
    let app = TestApp::new(pool);
    app.sign_in("jane").await;

    for path in ["/api/v1/changes", "/api/v1/users/jane/contributions"] {
        for (query, code) in [
            ("kind=", "invalid_query"),
            ("kind=moderated", "invalid_query"),
            ("kind=created,", "invalid_query"),
            ("kind=created&kind=edited", "invalid_query"),
            ("bots=", "invalid_query"),
            ("bots=only", "invalid_query"),
            ("bots=exclude&bots=include", "invalid_query"),
            ("language=", "invalid_language"),
            ("language=xx", "invalid_language"),
            ("cursor=", "invalid_cursor"),
            ("cursor=yesterday", "invalid_cursor"),
            ("limit=0", "invalid_limit"),
            ("limit=101", "invalid_limit"),
        ] {
            let response = app.read(&format!("{path}?{query}")).await;
            assert_eq!(response.status, StatusCode::BAD_REQUEST, "{path}?{query}");
            assert_eq!(response.error_code(), code, "{path}?{query}");
        }
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn pages_through_mixed_sources_without_gaps_or_duplicates(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    app.every_kind(&jane, &john).await;

    let everything = app.changes("").await.ids();
    assert_eq!(everything.len(), 10);
    assert!(everything.is_sorted_by(|newer, older| newer > older));
    for limit in [1, 3, 4, 10, 100] {
        assert_eq!(
            app.collect_pages("/api/v1/changes", limit).await,
            everything,
            "{limit}"
        );
    }

    let mut contributions = Vec::new();
    for username in ["jane", "john"] {
        let path = format!("/api/v1/users/{username}/contributions");
        let own = app.collect_pages(&path, 2).await;
        assert_eq!(own.len(), 5);
        contributions.extend(own);
    }
    contributions.sort_unstable_by(|first, second| second.cmp(first));
    assert_eq!(contributions, everything);

    let cursor = &everything[3];
    app.create_article(&jane, "en", "later").await;
    assert_eq!(
        app.changes(&format!("?cursor={cursor}")).await.ids(),
        everything[4..]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn combines_a_change_of_language_and_slug(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "en", "bread").await;
    app.change_language(
        &jane,
        article.id(),
        &json!({
            "language": "de",
            "expected_language": "en",
            "slug": "brot",
            "expected_slug": "bread",
            "reason": "German text"
        }),
    )
    .await;

    let page = app.changes("").await;

    assert_eq!(page.kinds(), ["language_changed", "created"]);
    let details = &page.changes()[0]["details"];
    assert_eq!(details["previous_language"], "en");
    assert_eq!(details["language"], "de");
    assert_eq!(details["previous_slug"], "bread");
    assert_eq!(details["slug"], "brot");
    assert_eq!(details["reason"], "German text");
}

#[sqlx::test(migrations = "../migrations")]
async fn includes_language_changes_from_before_article_addresses(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = Uuid::now_v7();
    insert_undetermined_article(
        &app.pool,
        article,
        jane.user_id,
        "old",
        "Old",
        &document("Old"),
    )
    .await;
    let earlier = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO article_language_changes
             (id, article_id, previous_language, language, actor_id, created_at)
         VALUES ($1, $2, 'und', 'fr', $3, now() - interval '1 day')",
    )
    .bind(earlier)
    .bind(article)
    .bind(jane.user_id)
    .execute(&app.pool)
    .await
    .unwrap();

    let only_earlier = app.changes("?kind=language_changed").await;
    assert_eq!(only_earlier.ids(), [earlier.to_string()]);
    app.change_language(
        &jane,
        &article.to_string(),
        &json!({ "language": "de", "expected_language": "und" }),
    )
    .await;

    for page in [
        app.changes("?kind=language_changed").await,
        app.contributions("jane", "?kind=language_changed").await,
    ] {
        assert_eq!(page.changes().len(), 2, "{}", page.body);
        assert_eq!(page.changes()[0]["details"]["slug"], "old");
        assert_eq!(page.ids()[1], earlier.to_string());
        assert_eq!(
            page.changes()[1]["details"],
            json!({
                "previous_language": "und",
                "language": "fr",
                "previous_slug": null,
                "previous_slug_redacted": false,
                "slug": null,
                "slug_redacted": false,
                "reason": null,
                "reason_redacted": false
            })
        );
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn never_shows_redacted_content(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("operator").await;
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "en", "secret-name").await;
    let id = article.id().to_owned();
    let second = app
        .edit(
            &jane,
            &id,
            article.revision_id(),
            "Neutral title",
            "Secret summary",
        )
        .await;
    app.edit(
        &jane,
        &id,
        second.revision_id(),
        "Neutral title",
        "Later edit",
    )
    .await;
    app.translate(&jane, second.revision_id(), "de", "neutral")
        .await;
    app.change_slug(&jane, &id, "en", "secret-name", "plain-name")
        .await;
    app.redact(
        &admin,
        &id,
        &json!({
            "summaries": [article.revision_id(), second.revision_id()],
            "addresses": [app.address_id("en", "secret-name").await]
        }),
    )
    .await;

    for page in [
        app.changes("").await,
        app.contributions("jane", "").await,
        app.changes("?language=en").await,
    ] {
        let text = page.body.to_string().to_lowercase();
        assert!(!text.contains("secret"), "{text}");
        let find = |kind: &str| {
            page.changes()
                .iter()
                .filter(|change| change["kind"] == kind && change["article"]["id"] == id.as_str())
                .collect::<Vec<_>>()
        };
        let moved = &find("address_changed")[0]["details"];
        assert!(moved["previous_slug"].is_null());
        assert_eq!(moved["previous_slug_redacted"], true);
        assert_eq!(moved["slug"], "plain-name");
        assert_eq!(moved["slug_redacted"], false);
        assert!(moved["reason"].is_null());
        assert_eq!(moved["reason_redacted"], true);
        let edits = find("edited");
        assert_eq!(edits[0]["revision"]["summary"], "Later edit");
        for change in [edits[1], find("created")[0]] {
            assert_eq!(change["revision"]["summary"], "");
            assert_eq!(change["revision"]["summary_redacted"], true);
            assert!(change["revision"]["redacted_at"].is_string());
        }
    }
    assert!(app.contributions("operator", "").await.changes().is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn marks_redacted_titles_of_articles_and_linked_articles(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let german = app.create_article(&jane, "de", "brot").await;
    let english = app.create_article(&jane, "en", "bread").await;
    app.link(&jane, german.id(), english.id()).await;
    app.execute(
        "UPDATE articles SET title = '', title_redacted = true WHERE id = $1",
        english.id(),
    )
    .await;

    let page = app.changes("").await;

    assert_eq!(page.kinds(), ["translation_linked", "created", "created"]);
    let linked = &page.changes()[0]["details"]["linked_article"];
    for article in [linked, &page.changes()[1]["article"]] {
        assert_eq!(article["id"], english.id());
        assert_eq!(article["title"], "");
        assert_eq!(article["title_redacted"], true);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn omits_addresses_that_a_redaction_replaced(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "en", "private-name").await;
    let id = article.id().to_owned();
    for (from, to, reason, actor) in [
        (
            "private-name",
            "removed-0123456789ab",
            "Removed for legal reasons",
            Some(jane.user_id),
        ),
        (
            "removed-0123456789ab",
            "removed-0123456789abcdef01234567",
            "Removed for legal reasons",
            None,
        ),
        (
            "removed-0123456789abcdef01234567",
            "removed-492101234567",
            "Our archive number",
            Some(jane.user_id),
        ),
    ] {
        let mut transaction = app.pool.begin().await.unwrap();
        sqlx::query(
            "INSERT INTO article_addresses (language, slug, article_id) VALUES ('en', $1, $2)",
        )
        .bind(to)
        .bind(uuid(&id))
        .execute(&mut *transaction)
        .await
        .unwrap();
        sqlx::query("UPDATE articles SET slug = $1 WHERE id = $2")
            .bind(to)
            .bind(uuid(&id))
            .execute(&mut *transaction)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO article_address_changes
                 (id, article_id, previous_language, previous_slug, language, slug,
                  claims_address, reason, actor_id)
             VALUES ($1, $2, 'en', $3, 'en', $4, true, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(uuid(&id))
        .bind(from)
        .bind(to)
        .bind(reason)
        .bind(actor)
        .execute(&mut *transaction)
        .await
        .unwrap();
        transaction.commit().await.unwrap();
    }

    for page in [app.changes("").await, app.contributions("jane", "").await] {
        assert_eq!(page.kinds(), ["address_changed", "created"]);
        assert_eq!(page.changes()[0]["details"]["reason"], "Our archive number");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_only_the_contributions_of_the_account(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    app.every_kind(&jane, &john).await;

    let of_jane = app.contributions("Jane", "").await;
    assert_eq!(
        of_jane.kinds(),
        [
            "translation_linked",
            "address_changed",
            "created",
            "restored",
            "created"
        ]
    );
    let of_john = app.contributions("john", "").await;
    assert_eq!(
        of_john.kinds(),
        [
            "translation_unlinked",
            "text_kind_changed",
            "language_changed",
            "translated",
            "edited"
        ]
    );
    for (page, username) in [(&of_jane, "jane"), (&of_john, "john")] {
        assert!(
            page.changes()
                .iter()
                .all(|change| change["actor"]["username"] == username)
        );
    }
    assert_eq!(
        app.contributions("john", "?language=de&kind=translated,edited")
            .await
            .kinds(),
        ["translated"]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn hides_accounts_without_a_public_profile(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_account("unverified").await;
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', 'archivist')")
        .bind(Uuid::now_v7())
        .execute(&app.pool)
        .await
        .unwrap();

    for username in ["nobody", "unverified", "not%20a%20name", "%FF"] {
        let response = app
            .read(&format!("/api/v1/users/{username}/contributions"))
            .await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{username}");
        assert_eq!(response.error_code(), "not_found");
    }
    assert!(
        app.contributions("archivist", "")
            .await
            .changes()
            .is_empty()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn never_shows_drafts(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "en", "public").await;
    app.create_draft(
        &jane,
        json!({ "language": "en", "slug": "hidden", "document": document("Hidden draft") }),
    )
    .await;
    app.create_draft(
        &jane,
        json!({
            "article_id": article.id(),
            "base_revision_id": article.revision_id(),
            "document": document("Hidden edit")
        }),
    )
    .await;
    app.create_draft(
        &jane,
        json!({
            "translation_source_revision_id": article.revision_id(),
            "language": "de",
            "slug": "hidden-translation",
            "document": document("Hidden translation")
        }),
    )
    .await;

    for page in [app.changes("").await, app.contributions("jane", "").await] {
        assert_eq!(page.kinds(), ["created"]);
        assert!(!page.body.to_string().to_lowercase().contains("hidden"));
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn revalidates_cached_pages(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.create_article(&jane, "en", "first").await;

    for path in ["/api/v1/changes", "/api/v1/users/jane/contributions"] {
        let page = app.list(path).await;
        assert_eq!(page.headers[CACHE_CONTROL], "public, max-age=60");
        let request = || {
            Request::get(path)
                .header(IF_NONE_MATCH, &page.headers[ETAG])
                .body(Body::empty())
                .unwrap()
        };
        let unchanged = app.dispatch(request()).await;
        assert_eq!(unchanged.status, StatusCode::NOT_MODIFIED);
        assert!(unchanged.body.is_null());
    }

    let before = app.list("/api/v1/changes").await;
    app.create_article(&jane, "en", "second").await;
    let after = app.list("/api/v1/changes").await;
    assert_ne!(before.headers[ETAG], after.headers[ETAG]);
}

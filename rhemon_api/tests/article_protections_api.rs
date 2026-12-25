// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[allow(dead_code)]
#[path = "common/moderation.rs"]
mod moderation;

use axum::http::{
    Method, StatusCode,
    header::{CACHE_CONTROL, ETAG, VARY},
};
use moderation::{ARTICLE_CHANGES, ApiResponse, Session, TestApp, document, licence, parse_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const REASON: &str = "Edit war";
const NOTE: &str = "See the secret case file";
const FAR_FUTURE: &str = "2199-01-31T12:00:00Z";

fn protection_path(article: Uuid) -> String {
    format!("/api/v1/articles/{article}/protection")
}

fn history_path(article: Uuid) -> String {
    format!("/api/v1/articles/{article}/protections")
}

async fn protect(app: &TestApp, actor: &Session, article: Uuid) -> ApiResponse {
    app.write(
        Method::PUT,
        &protection_path(article),
        actor,
        json!({ "reason": REASON, "internal_note": NOTE, "expires_at": FAR_FUTURE }),
    )
    .await
}

async fn lift(app: &TestApp, actor: &Session, article: Uuid) -> ApiResponse {
    app.write(
        Method::DELETE,
        &protection_path(article),
        actor,
        Value::Null,
    )
    .await
}

async fn status(app: &TestApp, article: Uuid, viewer: Option<&Session>) -> ApiResponse {
    app.read(&protection_path(article), viewer)
        .await
        .expect(StatusCode::OK)
}

async fn insert_protection(app: &TestApp, article: Uuid, expired: bool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO article_protections
             (id, article_id, reason, internal_note, created_by, created_at, expires_at)
         VALUES ($1, $2, 'Edit war', 'Note', gen_random_uuid(), now() - interval '2 hours',
                 CASE WHEN $3 THEN now() - interval '1 hour' END)",
    )
    .bind(id)
    .bind(article)
    .bind(expired)
    .execute(&app.pool)
    .await
    .unwrap();
    id
}

async fn head_revision(app: &TestApp, article: Uuid) -> Uuid {
    sqlx::query_scalar("SELECT head_revision_id FROM articles WHERE id = $1")
        .bind(article)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn article_state(app: &TestApp, article: Uuid) -> Value {
    sqlx::query_scalar("SELECT to_jsonb(articles) FROM articles WHERE id = $1")
        .bind(article)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn protects_an_article_from_every_change(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["articles.protect"]).await;
    for (index, kind) in ARTICLE_CHANGES.into_iter().enumerate() {
        let jane = app.sign_in(&format!("author{index}")).await;
        let change = app.prepare_change(&jane, kind).await;
        protect(&app, &mona, change.article)
            .await
            .expect(StatusCode::OK);
        let before = article_state(&app, change.article).await;

        let rejected = app.apply(&jane, &change).await;
        assert_eq!(rejected.status, StatusCode::FORBIDDEN, "{kind}");
        assert_eq!(
            rejected.body["error"]["code"], "article_protected",
            "{kind}"
        );
        assert_eq!(
            rejected.body["error"]["details"],
            json!({ "expires_at": FAR_FUTURE }),
            "{kind}"
        );
        assert_eq!(article_state(&app, change.article).await, before, "{kind}");

        app.hold(&jane, &["articles.edit_protected"]).await;
        let allowed = app.apply(&jane, &change).await;
        assert!(allowed.status.is_success(), "{kind}: {}", allowed.body);
        assert_ne!(article_state(&app, change.article).await, before, "{kind}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn protects_the_article_that_is_linked(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let change = app.prepare_change(&jane, "link a translation").await;
    let linked = parse_id(&change.body["article_id"]);
    insert_protection(&app, linked, false).await;

    app.apply(&jane, &change)
        .await
        .expect_error(StatusCode::FORBIDDEN, "article_protected");
}

#[sqlx::test(migrations = "../migrations")]
async fn protects_the_translation_links_of_an_article_from_every_side(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let change = app.prepare_change(&jane, "unlink a translation").await;
    let translation: Uuid = sqlx::query_scalar(
        "SELECT others.id
         FROM articles
         JOIN articles AS others USING (translation_group_id)
         WHERE articles.id = $1 AND others.id <> $1",
    )
    .bind(change.article)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    insert_protection(&app, translation, false).await;

    app.apply(&jane, &change)
        .await
        .expect_error(StatusCode::FORBIDDEN, "article_protected");

    app.hold(&jane, &["articles.edit_protected"]).await;
    let allowed = app.apply(&jane, &change).await;
    assert!(allowed.status.is_success(), "{}", allowed.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn lifted_and_expired_protections_have_no_effect(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["articles.protect"]).await;
    let jane = app.sign_in("jane").await;

    let lifted = app.prepare_change(&jane, "publish").await;
    protect(&app, &mona, lifted.article)
        .await
        .expect(StatusCode::OK);
    lift(&app, &mona, lifted.article)
        .await
        .expect(StatusCode::NO_CONTENT);
    app.apply(&jane, &lifted).await.expect(StatusCode::CREATED);

    let expired = app.prepare_change(&jane, "publish").await;
    insert_protection(&app, expired.article, true).await;
    assert!(status(&app, expired.article, None).await.body["protection"].is_null());
    app.apply(&jane, &expired).await.expect(StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_requests_without_effect_drafts_and_translations_possible(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "en").await;
    insert_protection(&app, article, false).await;
    let revision = head_revision(&app, article).await;

    for (path, body) in [
        (
            "text-kind",
            json!({ "text_kind": "article", "expected_kind": "article" }),
        ),
        (
            "language",
            json!({ "language": "en", "expected_language": "en" }),
        ),
    ] {
        let response = app
            .write(
                Method::PUT,
                &format!("/api/v1/articles/{article}/{path}"),
                &jane,
                body,
            )
            .await;
        assert!(response.status.is_success(), "{path}: {}", response.body);
    }
    let draft = json!({
        "kind": "article",
        "article_id": article,
        "base_revision_id": revision,
        "document": document("article", "Drafted")
    });
    app.prepare_draft(&jane, draft).await;
    let translation = json!({
        "kind": "article",
        "slug": "translated",
        "language": "de",
        "translation_source_revision_id": revision,
        "document": document("article", "Translated")
    });
    let (method, path, body) = app.prepare_draft(&jane, translation).await;
    let published = app.write(method, &path, &jane, body).await;
    assert!(published.status.is_success(), "{}", published.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn shows_the_protection_without_internal_data(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["articles.protect"]).await;
    let erin = app.sign_in("erin").await;
    app.hold(&erin, &["articles.edit_protected"]).await;
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "en").await;

    let unprotected = status(&app, article, None).await;
    assert!(unprotected.body["protection"].is_null());
    assert!(unprotected.body["can_edit"].is_null());
    assert_eq!(unprotected.headers[CACHE_CONTROL], "public, no-cache");
    assert_eq!(unprotected.headers[VARY], "cookie");
    assert!(unprotected.headers.contains_key(ETAG));
    let viewed = status(&app, article, Some(&jane)).await;
    assert_eq!(viewed.body["can_edit"], true);
    assert_eq!(viewed.headers[CACHE_CONTROL], "private, no-store");
    assert_eq!(viewed.headers[VARY], "cookie");

    let protected = protect(&app, &mona, article).await.expect(StatusCode::OK);
    let shown = status(&app, article, None).await;
    let slug = shown.body["article"]["slug"].as_str().unwrap();
    assert_eq!(
        shown.body,
        json!({
            "article": {
                "id": article,
                "language": "en",
                "slug": slug,
                "title": "First",
                "title_redacted": false,
                "text_kind": "article"
            },
            "protection": {
                "id": protected.body["protection"]["id"],
                "reason": REASON,
                "created_at": protected.body["protection"]["created_at"],
                "expires_at": FAR_FUTURE
            },
            "can_edit": null
        })
    );
    let by_address = app
        .read(&format!("/api/v1/articles/en:{slug}/protection"), None)
        .await
        .expect(StatusCode::OK);
    assert_eq!(by_address.headers[CACHE_CONTROL], "public, max-age=60");

    for (viewer, can_edit) in [(&jane, false), (&mona, false), (&erin, true)] {
        let viewed = status(&app, article, Some(viewer)).await;
        assert_eq!(viewed.body["can_edit"], can_edit);
        assert_eq!(viewed.body["protection"], shown.body["protection"]);
    }
    sqlx::query(
        "INSERT INTO account_restrictions (id, identity_id, reason, created_by)
         VALUES (gen_random_uuid(), $1, 'Vandalism', gen_random_uuid())",
    )
    .bind(erin.user_id)
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        status(&app, article, Some(&erin)).await.body["can_edit"],
        false
    );
    sqlx::query("UPDATE articles SET title = '', title_redacted = true WHERE id = $1")
        .bind(article)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        status(&app, article, None).await.body["article"]["title"],
        ""
    );
    app.read(&protection_path(Uuid::now_v7()), None)
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
}

#[sqlx::test(migrations = "../migrations")]
async fn records_replaced_and_lifted_protections(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["articles.protect"]).await;
    let article = app.create_article(&mona, "en").await;

    let first = protect(&app, &mona, article).await.expect(StatusCode::OK);
    assert_eq!(first.headers[CACHE_CONTROL], "no-store");
    let first = parse_id(&first.body["protection"]["id"]);
    let second = app
        .write(
            Method::PUT,
            &protection_path(article),
            &mona,
            json!({ "reason": "Still disputed" }),
        )
        .await
        .expect(StatusCode::OK);
    let second = parse_id(&second.body["protection"]["id"]);
    lift(&app, &mona, article)
        .await
        .expect(StatusCode::NO_CONTENT);
    lift(&app, &mona, article)
        .await
        .expect(StatusCode::NO_CONTENT);

    let history = app
        .read(&history_path(article), Some(&mona))
        .await
        .expect(StatusCode::OK);
    assert_eq!(history.body["article"]["id"], json!(article));
    let entries = history.body["protections"].as_array().unwrap();
    let actor = json!({ "id": mona.id(), "username": "mona" });
    assert_eq!(entries.len(), 2);
    for (entry, (id, end_kind)) in entries
        .iter()
        .zip([(second, "lifted"), (first, "replaced")])
    {
        assert_eq!(entry["id"], json!(id));
        assert_eq!(entry["end_kind"], end_kind);
        assert_eq!(entry["created_by"], actor);
        assert_eq!(entry["ended_by"], actor);
        assert!(entry["ended_at"].is_string());
    }
    assert_eq!(entries[1]["internal_note"], NOTE);

    let audited: Vec<_> = app
        .audit_entries(article)
        .await
        .into_iter()
        .map(|(action, actor, target_type, details)| {
            assert_eq!(actor, Some(mona.id()));
            assert_eq!(target_type, "article");
            (action, details)
        })
        .collect();
    assert_eq!(
        audited,
        [
            (
                "article.protected".to_owned(),
                json!({
                    "protection_id": first,
                    "replaced_protection_id": null,
                    "expires_at": FAR_FUTURE
                })
            ),
            (
                "article.protected".to_owned(),
                json!({
                    "protection_id": second,
                    "replaced_protection_id": first,
                    "expires_at": null
                })
            ),
            (
                "article.protection_lifted".to_owned(),
                json!({ "protection_id": second, "expires_at": null })
            ),
        ]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn follows_an_expired_protection(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["articles.protect"]).await;
    let article = app.create_article(&mona, "en").await;
    let expired = insert_protection(&app, article, true).await;

    let active = protect(&app, &mona, article).await.expect(StatusCode::OK);

    let history = app
        .read(&history_path(article), Some(&mona))
        .await
        .expect(StatusCode::OK);
    let entries = &history.body["protections"];
    assert_eq!(entries[0]["id"], active.body["protection"]["id"]);
    assert_eq!(entries[1]["id"], json!(expired));
    assert_eq!(entries[1]["ended_at"], entries[1]["expires_at"]);
    assert!(entries[1]["ended_by"].is_null());
    assert!(entries[1]["end_kind"].is_null());
    let (_, _, _, details) = app.audit_entries(article).await.remove(0);
    assert!(details["replaced_protection_id"].is_null());
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_protections_in_pages(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["articles.protect"]).await;
    let mut articles = Vec::new();
    for language in ["en", "de", "fr"] {
        articles.push(app.create_article(&mona, language).await);
    }
    insert_protection(&app, articles[0], true).await;
    protect(&app, &mona, articles[1])
        .await
        .expect(StatusCode::OK);
    protect(&app, &mona, articles[2])
        .await
        .expect(StatusCode::OK);
    articles.reverse();

    for (query, expected) in [
        ("", &articles[..2]),
        ("&state=active", &articles[..2]),
        ("&state=all", &articles[..]),
    ] {
        let mut listed = Vec::new();
        let mut cursor = String::new();
        loop {
            let path = format!("/api/v1/protections?limit=1{query}{cursor}");
            let page = app.read(&path, Some(&mona)).await.expect(StatusCode::OK);
            let entry = &page.body["protections"][0];
            assert_eq!(entry["article"]["title"], "First");
            assert!(entry["internal_note"].is_string());
            listed.push(parse_id(&entry["article"]["id"]));
            let Some(next) = page.body["next_cursor"].as_str() else {
                break;
            };
            cursor = format!("&cursor={next}");
        }
        assert_eq!(listed, expected, "{query}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_the_permission_to_manage_protections(pool: PgPool) {
    let app = TestApp::new(pool);
    let erin = app.sign_in("erin").await;
    app.hold(&erin, &["articles.edit_protected", "accounts.restrict"])
        .await;
    let article = app.create_article(&erin, "en").await;
    insert_protection(&app, article, false).await;

    protect(&app, &erin, article)
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    lift(&app, &erin, article)
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    for path in [
        history_path(article),
        "/api/v1/protections?state=all".to_owned(),
    ] {
        app.read(&path, Some(&erin))
            .await
            .expect_error(StatusCode::FORBIDDEN, "permission_denied");
        app.read(&path, None).await.expect(StatusCode::UNAUTHORIZED);
    }

    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["articles.protect"]).await;
    sqlx::query(
        "INSERT INTO account_restrictions (id, identity_id, reason, created_by)
         VALUES (gen_random_uuid(), $1, 'Vandalism', gen_random_uuid())",
    )
    .bind(mona.user_id)
    .execute(&app.pool)
    .await
    .unwrap();
    for response in [
        protect(&app, &mona, article).await,
        lift(&app, &mona, article).await,
    ] {
        response.expect_error(StatusCode::FORBIDDEN, "account_restricted");
    }
    assert!(status(&app, article, None).await.body["protection"].is_object());
}

#[sqlx::test(migrations = "../migrations")]
async fn validates_protections(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["articles.protect"]).await;
    let article = app.create_article(&mona, "en").await;

    for (body, field) in [
        (json!({ "reason": "" }), "reason"),
        (
            json!({ "reason": "a", "internal_note": "\u{2066}" }),
            "internal_note",
        ),
        (
            json!({ "reason": "a", "expires_at": "2020-01-01T00:00:00Z" }),
            "expires_at",
        ),
    ] {
        let response = app
            .write(Method::PUT, &protection_path(article), &mona, body)
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_protection");
        assert_eq!(response.body["error"]["details"], json!({ "field": field }));
    }
    protect(&app, &mona, Uuid::now_v7())
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
    assert!(status(&app, article, None).await.body["protection"].is_null());
}

#[sqlx::test(migrations = "../migrations")]
async fn serializes_publications_with_a_new_protection(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["articles.protect"]).await;
    let jane = app.sign_in("jane").await;

    for publishes_first in [true, false] {
        let change = app.prepare_change(&jane, "publish").await;
        let mut blocking = app.pool.begin().await.unwrap();
        sqlx::query("SELECT 1 FROM articles WHERE id = $1 FOR UPDATE")
            .bind(change.article)
            .execute(&mut *blocking)
            .await
            .unwrap();
        let publication = async {
            if !publishes_first {
                app.wait_for_lock_waiters(1).await;
            }
            app.apply(&jane, &change).await
        };
        let protection = async {
            if publishes_first {
                app.wait_for_lock_waiters(1).await;
            }
            protect(&app, &mona, change.article).await
        };
        let release = async {
            app.wait_for_lock_waiters(2).await;
            blocking.commit().await.unwrap();
        };
        let (published, protected, ()) = tokio::join!(publication, protection, release);

        protected.expect(StatusCode::OK);
        if publishes_first {
            published.expect(StatusCode::CREATED);
        } else {
            published.expect_error(StatusCode::FORBIDDEN, "article_protected");
        }
        let revision = head_revision(&app, change.article).await;
        app.write(
            Method::POST,
            &format!("/api/v1/articles/{}/revisions", change.article),
            &jane,
            json!({
                "base_revision_id": revision,
                "document": document("article", "Later"),
                "licence": licence()
            }),
        )
        .await
        .expect_error(StatusCode::FORBIDDEN, "article_protected");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_history_unchangeable(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "en").await;
    insert_protection(&app, article, false).await;

    for statement in [
        "UPDATE article_protections SET reason = 'Other'",
        "UPDATE article_protections SET ended_at = now()",
        "UPDATE article_protections
         SET ended_at = now(), ended_by = gen_random_uuid(), end_kind = 'lifted', reason = 'Other'",
        "DELETE FROM article_protections",
        "TRUNCATE article_protections",
    ] {
        assert!(
            sqlx::query(statement).execute(&app.pool).await.is_err(),
            "{statement}"
        );
    }
    sqlx::query(
        "UPDATE article_protections
         SET ended_at = now(), ended_by = gen_random_uuid(), end_kind = 'lifted'",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    assert!(
        sqlx::query("UPDATE article_protections SET end_kind = 'replaced'")
            .execute(&app.pool)
            .await
            .is_err()
    );
}

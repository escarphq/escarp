// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use axum::http::{Method, StatusCode};
use rhemon_api::licences::{CURRENT_LICENCE_KEY, CURRENT_TERMS_VERSION};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    ApiResponse, CASE, HEADING, INTRO, PARAGRAPH, ROOT, SECRET, Session, TestApp, document,
    document_with_block, profile_document, request,
};

const LAYER: &str = "Layer about the private person";
const NEUTRAL_LAYER: &str = "Neutral layer";
const STALE_BLOCK: &str = "00000000-0000-7000-8000-0000000000d1";
const OTHER_BLOCK: &str = "00000000-0000-7000-8000-0000000000d2";
const GROUP: &str = "00000000-0000-7000-8000-0000000000d3";
const SHAPE: &str = "00000000-0000-7000-8000-0000000000d4";
const CONNECTOR: &str = "00000000-0000-7000-8000-0000000000d5";
const SECRET_RELATION: &str = "Secret relation to a private person.";
const NOTE: &str = "00000000-0000-7000-8000-0000000000d6";
const NOTE_BLOCK: &str = "00000000-0000-7000-8000-0000000000d7";

fn named(mut document: Value, name: &str) -> Value {
    document["nodes"][INTRO]["name"] = json!(name);
    document
}

fn with_blocks(mut document: Value, blocks: &[(&str, &str)]) -> Value {
    document["nodes"][INTRO]["blocks"] = blocks
        .iter()
        .map(|(id, text)| {
            json!({
                "type": "paragraph",
                "id": id,
                "content": [{ "type": "text", "text": text }]
            })
        })
        .collect();
    document
}

fn stale_article() -> Value {
    named(
        document_with_block("Rhemon", "Stale edit.", STALE_BLOCK),
        LAYER,
    )
}

fn retitled(mut document: Value, title: &str) -> Value {
    document["nodes"][HEADING]["content"] = json!([{ "type": "text", "text": title }]);
    document
}

fn connected(mut document: Value) -> Value {
    document["nodes"][ROOT]["children"] = json!([HEADING, GROUP, SHAPE, CONNECTOR]);
    document["nodes"][GROUP] = json!({ "type": "group", "children": [INTRO] });
    document["nodes"][SHAPE] = json!({ "type": "shape", "shape": "rectangle", "fill": "#336699" });
    document["nodes"][CONNECTOR] = json!({
        "type": "connector",
        "from": { "node": GROUP },
        "to": { "node": SHAPE },
        "stroke": { "color": "#112233", "width": 2 },
        "alt": SECRET_RELATION
    });
    document
}

fn with_note(mut document: Value) -> Value {
    document["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(NOTE));
    document["nodes"][NOTE] = json!({
        "type": "text",
        "blocks": [{
            "type": "paragraph",
            "id": NOTE_BLOCK,
            "content": [{ "type": "text", "text": "Unrelated private remark." }]
        }]
    });
    document
}

fn moved_relation() -> Value {
    let mut document = connected(document_with_block("Rhemon", "Draft text.", STALE_BLOCK));
    document["nodes"][CONNECTOR]["from"] = json!({ "node": SHAPE });
    document["nodes"][CONNECTOR]["to"] = json!({ "node": HEADING });
    document
}

fn element_targets(revision: &str) -> Value {
    json!({ "revisions": [revision], "elements": [PARAGRAPH] })
}

fn licence() -> Value {
    json!({ "key": CURRENT_LICENCE_KEY, "terms_version": CURRENT_TERMS_VERSION })
}

fn assert_redacted_content(response: &ApiResponse) {
    assert_eq!(response.status, StatusCode::CONFLICT, "{}", response.body);
    assert_eq!(response.error_code(), "redacted_content");
}

fn assert_redaction_conflict(response: &ApiResponse, current: i64) {
    assert_eq!(response.status, StatusCode::CONFLICT, "{}", response.body);
    assert_eq!(response.error_code(), "draft_conflict");
    assert_eq!(response.body["error"]["details"]["reason"], "redaction");
    assert_eq!(
        response.body["error"]["details"]["current_version"],
        current
    );
}

fn revision_of(response: &ApiResponse) -> String {
    response.body["revision"]["id"].as_str().unwrap().to_owned()
}

impl TestApp {
    async fn created_article(&self, session: &Session, slug: &str, document: Value) -> String {
        let created = self
            .send(
                Method::POST,
                "/api/v1/articles",
                Some(session),
                Some(&json!({
                    "slug": slug,
                    "language": "en",
                    "summary": "Create article",
                    "document": document
                })),
            )
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
        created.body["id"].as_str().unwrap().to_owned()
    }

    async fn read_article(&self, article: &str) -> Value {
        let response = self
            .send(
                Method::GET,
                &format!("/api/v1/articles/{article}"),
                None,
                None,
            )
            .await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        response.body
    }

    async fn publish_at(
        &self,
        session: &Session,
        article: &str,
        base: &str,
        document: Value,
        generation: Option<u64>,
    ) -> ApiResponse {
        let mut body = json!({ "base_revision_id": base, "summary": "Edit", "document": document });
        if let Some(generation) = generation {
            body["redaction_generation"] = json!(generation);
        }
        self.send(
            Method::POST,
            &format!("/api/v1/articles/{article}/revisions"),
            Some(session),
            Some(&body),
        )
        .await
    }

    async fn redact_paragraph(&self, admin: &Session, article: &str, revision: &str) {
        let executed = self
            .execute(
                admin,
                &request(Uuid::now_v7(), article, &element_targets(revision)),
            )
            .await;
        assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    }

    async fn redacted_named_article(&self, admin: &Session, slug: &str) -> (String, Value) {
        let article = self
            .created_article(admin, slug, named(document("Rhemon", SECRET), LAYER))
            .await;
        let created = self.read_article(&article).await;
        assert_eq!(self.generation_of(admin, &article).await, 0);
        self.initialize_register(&format!("admin_{}", slug.replace('-', "_")))
            .await;
        self.redact_paragraph(admin, &article, created["revision"]["id"].as_str().unwrap())
            .await;
        let current = self.read_article(&article).await;
        assert!(current.get("redaction_generation").is_none(), "{current}");
        assert!(self.generation_of(admin, &article).await > 0);
        assert!(current["document"]["nodes"][INTRO].get("name").is_none());
        (article, current)
    }

    async fn generation_of(&self, session: &Session, article: &str) -> u64 {
        let response = self
            .send(
                Method::GET,
                &format!("/api/v1/articles/{article}/redaction-generation"),
                Some(session),
                None,
            )
            .await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        response.body["redaction_generation"].as_u64().unwrap()
    }

    async fn store_stale_draft(&self, draft: &str, document: Value) {
        sqlx::query(
            "UPDATE document_drafts SET document = $2, redaction_generation = 0
             WHERE id = $1::uuid",
        )
        .bind(draft)
        .bind(document)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn stored_generation(&self, draft: &str) -> u64 {
        let stored: i64 = sqlx::query_scalar(
            "SELECT redaction_generation FROM document_drafts WHERE id = $1::uuid",
        )
        .bind(draft)
        .fetch_one(&self.pool)
        .await
        .unwrap();
        u64::try_from(stored).unwrap()
    }

    async fn execute_targets(&self, admin: &Session, article: &str, revision: &str, element: &str) {
        let executed = self
            .execute(
                admin,
                &request(
                    Uuid::now_v7(),
                    article,
                    &json!({ "revisions": [revision], "elements": [element] }),
                ),
            )
            .await;
        assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    }

    async fn post(&self, session: &Session, path: &str, body: &Value) -> ApiResponse {
        self.send(Method::POST, path, Some(session), Some(body))
            .await
    }

    async fn cleared_fields(&self) -> Vec<(Uuid, String)> {
        sqlx::query_as(
            "SELECT DISTINCT element_id, field FROM redaction_cleared_fields ORDER BY 1, 2",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn wait_for_blocked_requests(&self, count: i64) {
        for _ in 0..500 {
            let blocked: i64 = sqlx::query_scalar(
                "SELECT count(*)
                 FROM pg_locks
                 JOIN pg_stat_activity ON pg_stat_activity.pid = pg_locks.pid
                 WHERE NOT pg_locks.granted AND pg_stat_activity.datname = current_database()",
            )
            .fetch_one(&self.pool)
            .await
            .unwrap();
            if blocked >= count {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the requests did not block on the database locks");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_cleared_names_only_from_stale_clients(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_stale_names").await;
    let (article, current) = app.redacted_named_article(&admin, "stale-names").await;
    let head = current["revision"]["id"].as_str().unwrap();
    let generation = app.generation_of(&admin, &article).await;

    for known in [None, Some(0), Some(generation - 1)] {
        let stale = app
            .publish_at(&admin, &article, head, stale_article(), known)
            .await;
        assert_redacted_content(&stale);
    }
    let renamed = named(current["document"].clone(), NEUTRAL_LAYER);
    let introduced = app
        .publish_at(&admin, &article, head, renamed.clone(), None)
        .await;
    assert_redacted_content(&introduced);
    let carried = app
        .publish_at(
            &admin,
            &article,
            head,
            retitled(current["document"].clone(), "Rhemon carried"),
            None,
        )
        .await;
    assert_eq!(carried.status, StatusCode::CREATED, "{}", carried.body);
    assert!(carried.body.get("redaction_generation").is_none());

    let fresh = app
        .publish_at(
            &admin,
            &article,
            &revision_of(&carried),
            renamed,
            Some(generation),
        )
        .await;
    assert_eq!(fresh.status, StatusCode::CREATED, "{}", fresh.body);
    let unchanged_name = app
        .publish_at(
            &admin,
            &article,
            &revision_of(&fresh),
            retitled(fresh.body["document"].clone(), "Rhemon renamed"),
            None,
        )
        .await;
    assert_eq!(
        unchanged_name.status,
        StatusCode::CREATED,
        "{}",
        unchanged_name.body
    );
    let restated = app
        .publish_at(
            &admin,
            &article,
            &revision_of(&unchanged_name),
            stale_article(),
            Some(generation),
        )
        .await;
    assert_eq!(restated.status, StatusCode::CREATED, "{}", restated.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_cleared_connector_descriptions_from_stale_clients(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_stale_relation").await;
    let article = app
        .created_article(
            &admin,
            "stale-relation",
            connected(document("Rhemon", SECRET)),
        )
        .await;
    let created = app.read_article(&article).await;
    app.initialize_register("admin_stale_relation").await;
    app.redact_paragraph(
        &admin,
        &article,
        created["revision"]["id"].as_str().unwrap(),
    )
    .await;
    let current = app.read_article(&article).await;
    assert!(!current.to_string().contains(SECRET_RELATION), "{current}");
    let head = current["revision"]["id"].as_str().unwrap();
    let stale = connected(document_with_block("Rhemon", "Stale edit.", STALE_BLOCK));

    let rejected = app
        .publish_at(&admin, &article, head, stale.clone(), None)
        .await;
    assert_redacted_content(&rejected);
    let generation = app.generation_of(&admin, &article).await;
    let fresh = app
        .publish_at(&admin, &article, head, stale, Some(generation))
        .await;
    assert_eq!(fresh.status, StatusCode::CREATED, "{}", fresh.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn checks_drafts_against_the_generation_of_their_last_save(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_stale_drafts").await;
    let (article, current) = app.redacted_named_article(&admin, "stale-drafts").await;
    let head = current["revision"]["id"].as_str().unwrap();
    let generation = app.generation_of(&admin, &article).await;
    let draft_body = |document: Value| {
        json!({
            "kind": "article",
            "article_id": article,
            "base_revision_id": head,
            "document": document
        })
    };

    let rejected = app
        .post(&admin, "/api/v1/drafts", &draft_body(stale_article()))
        .await;
    assert_redacted_content(&rejected);
    let draft = app
        .create_draft(&admin, &draft_body(current["document"].clone()))
        .await;
    assert_eq!(
        app.read_draft(&admin, &draft).await["redaction_generation"],
        generation
    );
    let path = format!("/api/v1/drafts/{draft}");
    let stale_save = app
        .send(
            Method::PUT,
            &path,
            Some(&admin),
            Some(&json!({ "version": 1, "document": stale_article() })),
        )
        .await;
    assert_redacted_content(&stale_save);

    app.store_stale_draft(&draft, stale_article()).await;
    assert_eq!(
        app.read_draft(&admin, &draft).await["redaction_generation"],
        0
    );
    let stale_publish = app
        .post(
            &admin,
            &format!("{path}/publish"),
            &json!({ "version": 1, "summary": "Publish" }),
        )
        .await;
    assert_redaction_conflict(&stale_publish, 2);
    let healed = app.read_draft(&admin, &draft).await;
    assert_eq!(healed["redaction_generation"], generation);
    assert_eq!(healed["draft"]["version"], 2);
    assert!(healed["document"]["nodes"][INTRO].get("name").is_none());

    let fresh_save = app
        .send(
            Method::PUT,
            &path,
            Some(&admin),
            Some(&json!({
                "version": 2,
                "document": stale_article(),
                "redaction_generation": generation
            })),
        )
        .await;
    assert_eq!(fresh_save.status, StatusCode::OK, "{}", fresh_save.body);
    let published = app
        .post(
            &admin,
            &format!("{path}/publish"),
            &json!({ "version": 3, "summary": "Publish" }),
        )
        .await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn heals_stored_drafts_that_hold_cleared_names_on_save(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_heal_save").await;
    let (article, current) = app.redacted_named_article(&admin, "heal-save").await;
    let generation = app.generation_of(&admin, &article).await;
    let draft = app
        .create_draft(
            &admin,
            &json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": current["revision"]["id"],
                "document": current["document"]
            }),
        )
        .await;
    app.store_stale_draft(&draft, named(current["document"].clone(), LAYER))
        .await;
    let path = format!("/api/v1/drafts/{draft}");
    let edited = retitled(current["document"].clone(), "Rhemon edited");

    let healing = app
        .send(
            Method::PUT,
            &path,
            Some(&admin),
            Some(&json!({
                "version": 1,
                "document": edited,
                "redaction_generation": generation
            })),
        )
        .await;
    assert_redaction_conflict(&healing, 2);
    let healed = app.read_draft(&admin, &draft).await;
    assert_eq!(healed["redaction_generation"], generation);
    assert!(healed["document"]["nodes"][INTRO].get("name").is_none());
    let stale_body = app
        .send(
            Method::PUT,
            &path,
            Some(&admin),
            Some(&json!({ "version": 2, "document": stale_article(), "redaction_generation": 0 })),
        )
        .await;
    assert_redacted_content(&stale_body);
    let saved = app
        .send(
            Method::PUT,
            &path,
            Some(&admin),
            Some(&json!({
                "version": 2,
                "document": edited,
                "redaction_generation": generation
            })),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_cleared_descriptions_from_drafts_by_element(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_moved_relation").await;
    let article = app
        .created_article(
            &admin,
            "moved-relation",
            with_note(connected(document("Rhemon", SECRET))),
        )
        .await;
    let created = app.read_article(&article).await;
    let draft = app
        .create_draft(
            &admin,
            &json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": created["revision"]["id"],
                "document": moved_relation()
            }),
        )
        .await;
    app.initialize_register("admin_moved_relation").await;
    app.redact_paragraph(
        &admin,
        &article,
        created["revision"]["id"].as_str().unwrap(),
    )
    .await;

    let rewritten = app.read_draft(&admin, &draft).await;
    assert!(
        !rewritten.to_string().contains(SECRET_RELATION),
        "{rewritten}"
    );
    let first_generation = app.generation_of(&admin, &article).await;
    assert_eq!(rewritten["redaction_generation"], first_generation);

    app.store_stale_draft(&draft, moved_relation()).await;
    assert_eq!(
        app.read_draft(&admin, &draft).await["redaction_generation"],
        0
    );
    let head = app.read_article(&article).await;
    let executed = app
        .execute(
            &admin,
            &request(
                Uuid::now_v7(),
                &article,
                &json!({ "revisions": [head["revision"]["id"]], "elements": [NOTE_BLOCK] }),
            ),
        )
        .await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);

    let cleared = app.read_draft(&admin, &draft).await;
    assert!(!cleared.to_string().contains(SECRET_RELATION), "{cleared}");
    assert_eq!(
        cleared["document"]["nodes"][CONNECTOR]["to"]["node"],
        HEADING
    );
    let second_generation = app.generation_of(&admin, &article).await;
    assert!(second_generation > first_generation);
    assert_eq!(cleared["redaction_generation"], second_generation);
}

#[sqlx::test(migrations = "../migrations")]
async fn checks_translations_against_the_generation_of_their_source(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_stale_source").await;
    let (source, current) = app.redacted_named_article(&admin, "stale-source").await;
    let generation = app.generation_of(&admin, &source).await;
    let translation = |generation: Option<u64>| {
        let mut body = json!({
            "kind": "article",
            "translation_source_revision_id": current["revision"]["id"],
            "slug": "stale-source-de",
            "language": "de",
            "document": stale_article()
        });
        if let Some(generation) = generation {
            body["redaction_generation"] = json!(generation);
        }
        body
    };

    let rejected = app.post(&admin, "/api/v1/drafts", &translation(None)).await;
    assert_redacted_content(&rejected);
    let draft = app
        .create_draft(&admin, &translation(Some(generation)))
        .await;
    assert_eq!(
        app.read_draft(&admin, &draft).await["redaction_generation"],
        generation
    );
    let published = app
        .post(
            &admin,
            &format!("/api/v1/drafts/{draft}/publish"),
            &json!({ "version": 1, "summary": "Translate" }),
        )
        .await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn checks_profile_documents_against_the_generation(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_stale_profile").await;
    let owner = app.sign_in("stale_jane").await;
    app.publish_profile(&owner, &named(profile_document("Jane", SECRET), LAYER))
        .await;
    app.initialize_register("admin_stale_profile").await;
    let executed = app
        .execute(
            &admin,
            &json!({
                "id": Uuid::now_v7(),
                "category": "privacy",
                "case_reference": CASE,
                "dry_run": true,
                "subject": { "type": "profile", "username": "stale_jane" },
                "targets": { "elements": [PARAGRAPH] }
            }),
        )
        .await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    let own = app
        .send(
            Method::GET,
            "/api/v1/account/profile/document",
            Some(&owner),
            None,
        )
        .await;
    assert_eq!(own.status, StatusCode::OK, "{}", own.body);
    let current = &own.body["profile_document"];
    let generation = current["redaction_generation"].as_u64().unwrap();
    assert!(generation > 0);
    assert!(current["document"]["nodes"][INTRO].get("name").is_none());
    let stale = named(
        with_blocks(profile_document("Jane", ""), &[(STALE_BLOCK, "Stale.")]),
        LAYER,
    );
    let draft_body = |generation: u64| {
        json!({
            "kind": "profile",
            "base_revision_id": current["revision_id"],
            "document": stale,
            "redaction_generation": generation
        })
    };

    let rejected = app.post(&owner, "/api/v1/drafts", &draft_body(0)).await;
    assert_redacted_content(&rejected);
    let rejected = app
        .post(&owner, "/api/v1/drafts", &draft_body(generation - 1))
        .await;
    assert_redacted_content(&rejected);
    let draft = app.create_draft(&owner, &draft_body(generation)).await;
    let published = app
        .post(
            &owner,
            &format!("/api/v1/drafts/{draft}/publish"),
            &json!({ "version": 1 }),
        )
        .await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.body);
    assert_eq!(
        published.body["profile_document"]["redaction_generation"],
        generation
    );
    let public = app
        .send(Method::GET, "/api/v1/users/stale_jane/document", None, None)
        .await;
    assert_eq!(public.status, StatusCode::OK, "{}", public.body);
    assert!(
        public.body["profile_document"]
            .get("redaction_generation")
            .is_none()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn restores_and_reverts_skip_the_presentation_check(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_stale_restore").await;
    let article = app
        .created_article(
            &admin,
            "stale-restore",
            named(
                with_blocks(document("Rhemon", ""), &[(OTHER_BLOCK, "Harmless.")]),
                LAYER,
            ),
        )
        .await;
    let first = app.head_of(&article).await;
    let second = app
        .publish_at(
            &admin,
            &article,
            &first,
            named(
                with_blocks(
                    document("Rhemon", ""),
                    &[(OTHER_BLOCK, "Harmless."), (PARAGRAPH, SECRET)],
                ),
                NEUTRAL_LAYER,
            ),
            None,
        )
        .await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.body);
    let second = revision_of(&second);
    app.initialize_register("admin_stale_restore").await;
    app.redact_paragraph(&admin, &article, &second).await;
    assert!(
        app.stored_document(&second).await["nodes"][INTRO]
            .get("name")
            .is_none()
    );

    let reverted = app
        .post(
            &admin,
            &format!("/api/v1/articles/{article}/revisions/{second}/revert"),
            &json!({ "base_revision_id": second, "licence": licence() }),
        )
        .await;
    assert_eq!(reverted.status, StatusCode::CREATED, "{}", reverted.body);
    assert_eq!(reverted.body["document"]["nodes"][INTRO]["name"], LAYER);
    let unnamed = app
        .post(
            &admin,
            &format!("/api/v1/articles/{article}/revisions/{second}/restore"),
            &json!({ "base_revision_id": revision_of(&reverted) }),
        )
        .await;
    assert_eq!(unnamed.status, StatusCode::CREATED, "{}", unnamed.body);
    let restored = app
        .post(
            &admin,
            &format!("/api/v1/articles/{article}/revisions/{first}/restore"),
            &json!({ "base_revision_id": revision_of(&unnamed) }),
        )
        .await;
    assert_eq!(restored.status, StatusCode::CREATED, "{}", restored.body);
    assert_eq!(restored.body["document"]["nodes"][INTRO]["name"], LAYER);
}

#[sqlx::test(migrations = "../migrations")]
async fn recreates_cleared_fields_with_a_newer_generation_after_a_restore(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_stale_replay").await;
    let article = app
        .created_article(
            &admin,
            "stale-replay",
            named(document("Rhemon", SECRET), LAYER),
        )
        .await;
    let head = app.head_of(&article).await;
    app.initialize_register("admin_stale_replay").await;
    app.snapshot().await;
    app.redact_paragraph(&admin, &article, &head).await;
    let original = app.generation_of(&admin, &article).await;
    let recorded = app.cleared_fields().await;
    assert!(recorded.contains(&(Uuid::parse_str(INTRO).unwrap(), "name".to_owned())));

    app.restore(true).await;
    assert!(app.cleared_fields().await.is_empty());
    app.replay("admin_stale_replay").await;

    assert_eq!(app.cleared_fields().await, recorded);
    assert!(app.generation_of(&admin, &article).await > original);
    let stale = app
        .publish_at(&admin, &article, &head, stale_article(), Some(original))
        .await;
    assert_redacted_content(&stale);
}

#[sqlx::test(migrations = "../migrations")]
async fn serializes_a_redaction_and_a_stale_publication(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_stale_race").await;
    let article = app
        .created_article(
            &admin,
            "stale-race",
            named(document("Rhemon", SECRET), LAYER),
        )
        .await;
    let head = app.head_of(&article).await;
    app.initialize_register("admin_stale_race").await;
    let redaction = request(Uuid::now_v7(), &article, &element_targets(&head));
    let digest = app.dry_run_digest(&admin, &redaction).await;
    let mut execution = redaction.clone();
    execution["dry_run"] = json!(false);
    execution["confirm_irreversible"] = json!(true);
    execution["dry_run_digest"] = json!(digest);

    let mut holder = app.pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM articles WHERE id = $1::uuid FOR UPDATE")
        .bind(&article)
        .execute(&mut *holder)
        .await
        .unwrap();
    let (executed, stale, ()) = tokio::join!(
        app.redact(&admin, &execution),
        async {
            app.wait_for_blocked_requests(1).await;
            app.publish_at(&admin, &article, &head, stale_article(), None)
                .await
        },
        async {
            app.wait_for_blocked_requests(2).await;
            holder.commit().await.unwrap();
        }
    );

    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    assert_redacted_content(&stale);
}

#[sqlx::test(migrations = "../migrations")]
async fn serves_the_generation_only_to_signed_in_clients(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_generation_read").await;
    let (article, _) = app.redacted_named_article(&admin, "generation-read").await;
    let path = format!("/api/v1/articles/{article}/redaction-generation");

    let anonymous = app.send(Method::GET, &path, None, None).await;
    assert_eq!(
        anonymous.status,
        StatusCode::UNAUTHORIZED,
        "{}",
        anonymous.body
    );
    let reader = app.sign_in("generation_reader").await;
    let response = app.send(Method::GET, &path, Some(&reader), None).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.headers["cache-control"], "private, no-store");
    let generation = response.body["redaction_generation"].as_u64().unwrap();
    assert_eq!(generation, app.generation_of(&admin, &article).await);
    let by_address = app
        .send(
            Method::GET,
            "/api/v1/articles/en:generation-read/redaction-generation",
            Some(&reader),
            None,
        )
        .await;
    assert_eq!(by_address.body["redaction_generation"], generation);
    let missing = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{}/redaction-generation", Uuid::now_v7()),
            Some(&reader),
            None,
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND, "{}", missing.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn clamps_generations_to_the_current_one(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_clamp_other").await;
    let article = app
        .created_article(&admin, "clamp", named(document("Rhemon", SECRET), LAYER))
        .await;
    let created = app.read_article(&article).await;
    let (other, _) = app.redacted_named_article(&admin, "clamp-other").await;
    let other_generation = app.generation_of(&admin, &other).await;
    let draft = app
        .create_draft(
            &admin,
            &json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": created["revision"]["id"],
                "document": created["document"],
                "redaction_generation": other_generation
            }),
        )
        .await;
    assert_eq!(app.stored_generation(&draft).await, 0);
    let saved = app
        .send(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            Some(&admin),
            Some(&json!({
                "version": 1,
                "document": created["document"],
                "redaction_generation": u64::MAX
            })),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(app.stored_generation(&draft).await, 0);

    app.redact_paragraph(
        &admin,
        &article,
        created["revision"]["id"].as_str().unwrap(),
    )
    .await;
    let generation = app.generation_of(&admin, &article).await;
    assert!(generation > other_generation);
    let head = app.head_of(&article).await;
    for known in [Some(other_generation), Some(generation - 1)] {
        let stale = app
            .publish_at(&admin, &article, &head, stale_article(), known)
            .await;
        assert_redacted_content(&stale);
    }
    sqlx::query("UPDATE document_drafts SET document = $2 WHERE id = $1::uuid")
        .bind(&draft)
        .bind(named(
            app.read_article(&article).await["document"].clone(),
            LAYER,
        ))
        .execute(&app.pool)
        .await
        .unwrap();
    let published = app
        .post(
            &admin,
            &format!("/api/v1/drafts/{draft}/publish"),
            &json!({ "version": 2, "summary": "Publish" }),
        )
        .await;
    assert_redaction_conflict(&published, 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn serves_the_stored_generation_while_a_draft_is_stale(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_stale_served").await;
    let mut source = with_note(named(document("Rhemon", SECRET), LAYER));
    source["nodes"][NOTE]["name"] = json!(NEUTRAL_LAYER);
    let article = app.created_article(&admin, "stale-served", source).await;
    let created = app.read_article(&article).await;
    let first = created["revision"]["id"].as_str().unwrap().to_owned();
    app.initialize_register("admin_stale_served").await;
    app.execute_targets(&admin, &article, &first, NOTE_BLOCK)
        .await;
    let first_generation = app.generation_of(&admin, &article).await;
    let current = app.read_article(&article).await;
    assert!(current["document"]["nodes"][NOTE].get("name").is_none());
    let draft = app
        .create_draft(
            &admin,
            &json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": current["revision"]["id"],
                "document": current["document"],
                "redaction_generation": first_generation
            }),
        )
        .await;
    assert_eq!(app.stored_generation(&draft).await, first_generation);

    app.execute_targets(
        &admin,
        &article,
        current["revision"]["id"].as_str().unwrap(),
        PARAGRAPH,
    )
    .await;
    let second_generation = app.generation_of(&admin, &article).await;
    assert!(second_generation > first_generation);
    let rewritten = app.read_draft(&admin, &draft).await;
    assert!(rewritten["document"]["nodes"][INTRO].get("name").is_none());
    assert_eq!(rewritten["redaction_generation"], second_generation);

    let mut stale = rewritten["document"].clone();
    stale["nodes"][INTRO]["name"] = json!(LAYER);
    sqlx::query("UPDATE document_drafts SET document = $2 WHERE id = $1::uuid")
        .bind(&draft)
        .bind(&stale)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(app.stored_generation(&draft).await, first_generation);
    assert_eq!(
        app.read_draft(&admin, &draft).await["redaction_generation"],
        first_generation
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn treats_every_held_value_as_cleared_when_the_head_is_unreadable(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_unreadable_head").await;
    let (article, current) = app.redacted_named_article(&admin, "unreadable-head").await;
    let head = current["revision"]["id"].as_str().unwrap();
    let generation = app.generation_of(&admin, &article).await;
    let carried = retitled(current["document"].clone(), "Rhemon carried");
    app.without_triggers(&format!(
        "UPDATE article_revisions SET document = jsonb_set(document, '{{schema}}', '999')
         WHERE id = '{head}'"
    ))
    .await;

    let stale = app
        .publish_at(
            &admin,
            &article,
            head,
            named(carried.clone(), NEUTRAL_LAYER),
            Some(generation - 1),
        )
        .await;
    assert_redacted_content(&stale);
    let unnamed = app
        .publish_at(&admin, &article, head, carried, Some(generation - 1))
        .await;
    assert_ne!(
        unnamed.body["error"]["code"], "redacted_content",
        "{}",
        unnamed.body
    );
}

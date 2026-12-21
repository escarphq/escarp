// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use axum::http::{Method, StatusCode};
use rhemon_api::redactions::ReplayReport;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{HEADING, ROOT, Session, TestApp, request};

const LEAD: &str = "00000000-0000-7000-8000-000000000011";
pub(super) const ALPHA: &str = "00000000-0000-7000-8000-000000000012";
const BETA: &str = "00000000-0000-7000-8000-000000000013";
const SECTION: &str = "00000000-0000-7000-8000-000000000014";
const SECTION_HEADING: &str = "00000000-0000-7000-8000-000000000015";
const SECTION_TEXT: &str = "00000000-0000-7000-8000-000000000016";
const DELTA: &str = "00000000-0000-7000-8000-000000000017";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Title,
    Alpha,
    Beta,
    Section,
    SectionTitle,
    Delta,
}

impl Part {
    fn words(self) -> &'static [&'static str] {
        match self {
            Self::Title => &["title"],
            Self::Alpha => &["alpha"],
            Self::Beta => &["beta"],
            Self::Section => &["gamma", "delta"],
            Self::SectionTitle => &["gamma"],
            Self::Delta => &["delta"],
        }
    }

    fn id_in(self, document: &Value) -> String {
        let child = |node: &str, position: usize| {
            document["nodes"][node]["children"][position]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let block = |node: &str, position: usize| {
            document["nodes"][node]["blocks"][position]["id"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let root = document["root"].as_str().unwrap();
        match self {
            Self::Title => child(root, 0),
            Self::Alpha => block(&child(root, 1), 0),
            Self::Beta => block(&child(root, 1), 1),
            Self::Section => child(root, 2),
            Self::SectionTitle => child(&child(root, 2), 0),
            Self::Delta => block(&child(&child(root, 2), 1), 0),
        }
    }
}

fn text(prefix: &str, word: &str) -> Value {
    json!([{ "type": "text", "text": format!("{prefix}{word}") }])
}

pub(super) fn story_document(prefix: &str) -> Value {
    let paragraph = |id: &str, word: &str| json!({ "type": "paragraph", "id": id, "content": text(prefix, word) });
    json!({
        "schema": 1,
        "root": ROOT,
        "nodes": {
            ROOT: { "type": "article", "children": [HEADING, LEAD, SECTION] },
            HEADING: { "type": "heading", "content": text(prefix, "title") },
            LEAD: { "type": "text", "blocks": [paragraph(ALPHA, "alpha"), paragraph(BETA, "beta")] },
            SECTION: { "type": "section", "children": [SECTION_HEADING, SECTION_TEXT] },
            SECTION_HEADING: { "type": "heading", "content": text(prefix, "gamma") },
            SECTION_TEXT: { "type": "text", "blocks": [paragraph(DELTA, "delta")] }
        }
    })
}

fn retold(document: &Value, prefix: &str) -> Value {
    let mut retold = document.clone();
    for (part, word) in [
        (Part::Title, "title"),
        (Part::Alpha, "alpha"),
        (Part::Beta, "beta"),
        (Part::SectionTitle, "gamma"),
        (Part::Delta, "delta"),
    ] {
        let id = part.id_in(document);
        for (node_id, node) in retold["nodes"].as_object_mut().unwrap() {
            if *node_id == id {
                node["content"] = text(prefix, word);
            }
            for block in node
                .get_mut("blocks")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                if block["id"] == id {
                    block["content"] = text(prefix, word);
                }
            }
        }
    }
    retold
}

pub(super) struct Story {
    pub(super) admin: Session,
    pub(super) article: String,
    pub(super) revisions: Vec<String>,
    prefixes: Vec<&'static str>,
    pub(super) removed: Vec<String>,
}

impl Story {
    pub(super) fn username(name: &str) -> String {
        format!("admin_{name}")
    }

    fn is_present(&self, word: &str) -> bool {
        !self.removed.iter().any(|removed| removed == word)
    }

    pub(super) fn remaining_words(&self, revision: usize) -> Vec<String> {
        ["title", "alpha", "beta", "gamma", "delta", "summary"]
            .iter()
            .map(|word| format!("{}{word}", self.prefixes[revision]))
            .filter(|word| self.is_present(word))
            .collect()
    }
}

impl TestApp {
    pub(super) async fn start_story(&self, name: &str) -> Story {
        let admin = self.sign_in_administrator(&Story::username(name)).await;
        let created = self
            .send(
                Method::POST,
                "/api/v1/articles",
                Some(&admin),
                Some(&json!({
                    "slug": name,
                    "language": "en",
                    "summary": "onesummary",
                    "document": story_document("one")
                })),
            )
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
        self.initialize_register(&Story::username(name)).await;
        Story {
            admin,
            article: created.body["id"].as_str().unwrap().to_owned(),
            revisions: vec![created.body["revision"]["id"].as_str().unwrap().to_owned()],
            prefixes: vec!["one"],
            removed: Vec::new(),
        }
    }

    pub(super) async fn retell(&self, story: &mut Story, prefix: &'static str) {
        let base = story.revisions.last().unwrap().clone();
        let document = retold(&self.stored_document(&base).await, prefix);
        let response = self
            .send(
                Method::POST,
                &format!("/api/v1/articles/{}/revisions", story.article),
                Some(&story.admin),
                Some(&json!({
                    "base_revision_id": base,
                    "summary": format!("{prefix}summary"),
                    "document": document
                })),
            )
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        story
            .revisions
            .push(response.body["revision"]["id"].as_str().unwrap().to_owned());
        story.prefixes.push(prefix);
    }

    pub(super) async fn redact_story(
        &self,
        story: &mut Story,
        revisions: &[usize],
        parts: &[Part],
        summaries: &[usize],
    ) -> Uuid {
        let mut elements = BTreeSet::new();
        for &revision in revisions {
            let document = self.stored_document(&story.revisions[revision]).await;
            for part in parts {
                elements.insert(part.id_in(&document));
                for word in part.words() {
                    story
                        .removed
                        .push(format!("{}{word}", story.prefixes[revision]));
                }
            }
        }
        for &revision in summaries {
            story
                .removed
                .push(format!("{}summary", story.prefixes[revision]));
        }
        let selected: Vec<&String> = revisions
            .iter()
            .map(|&index| &story.revisions[index])
            .collect();
        let cleared: Vec<&String> = summaries
            .iter()
            .map(|&index| &story.revisions[index])
            .collect();
        let mut targets = json!({ "revisions": selected });
        if !elements.is_empty() {
            targets["elements"] = json!(elements);
        }
        if !cleared.is_empty() {
            targets["summaries"] = json!(cleared);
        }
        let id = Uuid::now_v7();
        let response = self
            .execute(&story.admin, &request(id, &story.article, &targets))
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        assert_eq!(response.body["register"], "written");
        id
    }

    pub(super) async fn public_reads(&self, article: &str) -> String {
        let mut paths: Vec<String> = [
            "",
            "/revisions",
            "/address-changes",
            "/language-changes",
            "/language-address-changes",
            "/translations",
        ]
        .iter()
        .map(|suffix| format!("/api/v1/articles/{article}{suffix}"))
        .collect();
        let article_id = Uuid::parse_str(article).unwrap();
        let revisions: Vec<Uuid> =
            sqlx::query_scalar("SELECT id FROM article_revisions WHERE article_id = $1")
                .bind(article_id)
                .fetch_all(&self.pool)
                .await
                .unwrap();
        paths.extend(
            revisions
                .iter()
                .map(|revision| format!("/api/v1/articles/{article}/revisions/{revision}")),
        );
        let current: String =
            sqlx::query_scalar("SELECT language || ':' || slug FROM articles WHERE id = $1")
                .bind(article_id)
                .fetch_one(&self.pool)
                .await
                .unwrap();
        paths.push(format!("/api/v1/articles/{current}"));
        let mut reads = String::new();
        for path in paths {
            let response = self.send(Method::GET, &path, None, None).await;
            assert_eq!(response.status, StatusCode::OK, "{path}: {}", response.body);
            reads.push_str(&response.body.to_string());
            reads.push('\n');
        }
        reads
    }

    pub(super) async fn assert_removed(&self, article: &str, removed: &[String]) {
        let reads = self.public_reads(article).await;
        for word in removed {
            assert!(!reads.contains(word.as_str()), "{word} is public: {reads}");
        }
    }

    pub(super) async fn resolves(&self, address: &str) -> StatusCode {
        self.send(
            Method::GET,
            &format!("/api/v1/articles/{address}"),
            None,
            None,
        )
        .await
        .status
    }

    pub(super) async fn assert_story_removed(&self, story: &Story, report: &ReplayReport) {
        self.assert_removed(&story.article, &story.removed).await;
        for entry in &report.entries {
            assert_eq!(entry.fallbacks, 0, "{report}");
            assert_eq!(entry.unresolved, 0, "{report}");
        }
        for (index, revision) in story.revisions.iter().enumerate() {
            let response = self
                .send(
                    Method::GET,
                    &format!("/api/v1/articles/{}/revisions/{revision}", story.article),
                    None,
                    None,
                )
                .await;
            if response.status == StatusCode::NOT_FOUND {
                continue;
            }
            let text = response.body.to_string();
            for word in story.remaining_words(index) {
                assert!(text.contains(&word), "{word} is missing: {text}");
            }
        }
        self.check().await.unwrap();
        rhemon_api::redactions::check_outstanding_removals(&self.pool)
            .await
            .unwrap();
    }

    pub(super) async fn rename(&self, session: &Session, article: &str, from: &str, to: &str) {
        let response = self
            .send(
                Method::PUT,
                &format!("/api/v1/articles/{article}/slug"),
                Some(session),
                Some(&json!({
                    "slug": to,
                    "expected_slug": from,
                    "expected_language": "en",
                    "reason": "Better name for the subject"
                })),
            )
            .await;
        assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    }

    pub(super) async fn address_id(&self, article: &str, language: &str, slug: &str) -> Uuid {
        sqlx::query_scalar(
            "SELECT id FROM article_addresses
             WHERE article_id = $1 AND language = $2 AND slug = $3",
        )
        .bind(Uuid::parse_str(article).unwrap())
        .bind(language)
        .bind(slug)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    pub(super) async fn redact_address(
        &self,
        admin: &Session,
        article: &str,
        address: Uuid,
    ) -> Uuid {
        let id = Uuid::now_v7();
        let response = self
            .execute(
                admin,
                &request(id, article, &json!({ "addresses": [address] })),
            )
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        id
    }

    pub(super) fn edit_entry(&self, id: Uuid, edit: impl FnOnce(&mut Value)) {
        let path = self.register_file(&format!("{id}.json"));
        let mut entry: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        edit(&mut entry);
        std::fs::write(&path, entry.to_string()).unwrap();
    }

    pub(super) async fn without_triggers(&self, statement: &str) {
        let mut transaction = self.pool.begin().await.unwrap();
        for statement in ["SET LOCAL session_replication_role = replica", statement] {
            sqlx::query(sqlx::AssertSqlSafe(statement.to_owned()))
                .execute(&mut *transaction)
                .await
                .unwrap();
        }
        transaction.commit().await.unwrap();
    }

    pub(super) async fn make_unreadable(&self, summary: &str) {
        self.without_triggers(&format!(
            "UPDATE article_revisions SET document = jsonb_set(document, '{{schema}}', '999')
             WHERE summary = '{summary}'"
        ))
        .await;
    }

    pub(super) async fn only_draft(&self) -> String {
        sqlx::query_scalar("SELECT document::text FROM document_drafts")
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

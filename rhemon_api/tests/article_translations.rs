// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[path = "common/migrations.rs"]
mod migrations;
#[path = "common/undetermined_articles.rs"]
mod undetermined_articles;

use std::{borrow::Cow, collections::HashMap};

use migrations::{apply_all_migrations, apply_migrations_before};
use rhemon_api::articles::RedactionGeneration;
use rhemon_api::licences::LicenceReference;
use rhemon_api::{
    accounts::IdentityId,
    articles::{
        ArticleId, ArticleLookup, ArticleSlug, ChangeArticleAddressError, CreateArticleError,
        LinkTranslationError, PublishRevisionError, PublishingLimits, RevisionId, RevisionSummary,
        TRANSLATION_LINK_CHANGES_PER_ACCOUNT, TextKind, UnlinkTranslationError,
        change_article_language, create_article, find_article, link_article_translation,
        list_article_translations, publish_revision, unlink_article_translation,
    },
    config::{ArticleConfig, DraftConfig},
    content_language::ContentLanguage,
    drafts::{DraftLimits, DraftTarget, PublishDraftError, create_draft, publish_draft},
};
use rhemon_core::document::Document;
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::task::JoinSet;
use undetermined_articles::insert_undetermined_article;
use uuid::Uuid;

const TRANSLATIONS_MIGRATION: i64 = 20_261_220_140_000;
const CHECK_VIOLATION: &str = "23514";
const INTEGRITY_CONSTRAINT_VIOLATION: &str = "23000";
const RESTRICT_VIOLATION: &str = "23001";
const LANGUAGES: [&str; 6] = ["de", "en", "en-GB", "fr", "ja", "pt-BR"];
const ARTICLES: usize = 8;
const ACTORS: usize = 24;
const WORKERS: usize = 16;
const OPERATIONS_PER_WORKER: usize = 30;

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

async fn read_revision(
    pool: &PgPool,
    lookup: &ArticleLookup,
    revision: RevisionId,
) -> Result<rhemon_api::articles::ArticleRevision, rhemon_api::articles::FindArticleError> {
    rhemon_api::articles::find_revision(
        pool,
        &rhemon_api::document_reads::DocumentReads::default(),
        lookup,
        revision,
    )
    .await
    .map(|(article, _)| article)
}

fn document_value(title: &str) -> Value {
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
                    "content": [{ "type": "text", "text": "Text." }]
                }]
            }
        }
    })
}

fn document(title: &str) -> Document {
    Document::from_value(document_value(title)).unwrap()
}

fn language(input: &str) -> ContentLanguage {
    ContentLanguage::parse(input).unwrap()
}

fn slug(input: &str) -> ArticleSlug {
    ArticleSlug::parse(input).unwrap()
}

fn summary() -> RevisionSummary {
    RevisionSummary::parse("").unwrap()
}

fn publishing_limits() -> PublishingLimits {
    PublishingLimits {
        creations: 1_000,
        revisions: 1_000,
        ..PublishingLimits::from(&ArticleConfig::default())
    }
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

async fn create(pool: &PgPool, author: IdentityId, tag: &str, article_slug: &str) -> ArticleId {
    create_article(
        pool,
        author,
        &slug(article_slug),
        language(tag),
        TextKind::Article,
        &document(article_slug),
        &summary(),
        &publishing_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .unwrap()
    .article_id
}

async fn head_revision(pool: &PgPool, article: ArticleId) -> RevisionId {
    read_article(pool, &ArticleLookup::Id(article))
        .await
        .unwrap()
        .revision
        .id
}

async fn stored_group(pool: &PgPool, article: ArticleId) -> Option<Uuid> {
    sqlx::query_scalar("SELECT translation_group_id FROM articles WHERE id = $1")
        .bind(article)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn current_language(pool: &PgPool, article: ArticleId) -> ContentLanguage {
    read_article(pool, &ArticleLookup::Id(article))
        .await
        .unwrap()
        .language
}

async fn translate(
    pool: &PgPool,
    author: IdentityId,
    source: RevisionId,
    tag: &str,
    article_slug: &str,
) -> Result<ArticleId, PublishDraftError> {
    let draft = create_draft(
        pool,
        author,
        DraftTarget::Translation {
            source_revision_id: source,
            slug: Some(slug(article_slug)),
            language: language(tag),
            text_kind: None,
        },
        document_value(article_slug),
        RedactionGeneration::default(),
        &draft_limits(),
    )
    .await
    .unwrap();
    publish_draft(
        pool,
        draft_reads(),
        author,
        draft.metadata.id,
        draft.metadata.version,
        &summary(),
        &publishing_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .map(|published| published.article_id)
}

async fn link(
    pool: &PgPool,
    actor: IdentityId,
    article: ArticleId,
    other: ArticleId,
) -> Result<(), LinkTranslationError> {
    link_article_translation(pool, &ArticleLookup::Id(article), other, actor).await
}

async fn history_rows(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM article_translation_changes")
        .fetch_one(pool)
        .await
        .unwrap()
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound
    }
}

async fn run_random_operation(
    pool: &PgPool,
    random: &mut Lcg,
    articles: &[ArticleId],
    actors: &[IdentityId],
    step: usize,
) -> Result<(), String> {
    let actor = actors[random.next(actors.len())];
    let article = articles[random.next(articles.len())];
    let other = articles[random.next(articles.len())];
    let tag = LANGUAGES[random.next(LANGUAGES.len())];
    match random.next(5) {
        0 | 1 => match link(pool, actor, article, other).await {
            Ok(())
            | Err(
                LinkTranslationError::SameArticle
                | LinkTranslationError::TranslationExists { .. }
                | LinkTranslationError::GroupsDiffer,
            ) => Ok(()),
            Err(error) => Err(format!("link: {error:?}")),
        },
        2 => {
            let group = stored_group(pool, article).await.unwrap_or_else(Uuid::nil);
            match unlink_article_translation(pool, &ArticleLookup::Id(article), group, actor).await
            {
                Ok(()) | Err(UnlinkTranslationError::GroupConflict) => Ok(()),
                Err(error) => Err(format!("unlink: {error:?}")),
            }
        }
        3 => {
            let source = head_revision(pool, article).await;
            let article_slug = format!("translation-{step}");
            match translate(pool, actor, source, tag, &article_slug).await {
                Ok(_)
                | Err(PublishDraftError::Create(CreateArticleError::TranslationExists {
                    ..
                })) => Ok(()),
                Err(error) => Err(format!("translate: {error:?}")),
            }
        }
        _ if step.is_multiple_of(2) => {
            let base = head_revision(pool, article).await;
            match publish_revision(
                pool,
                &ArticleLookup::Id(article),
                base,
                actor,
                &document("Revised"),
                &summary(),
                &publishing_limits(),
                Some(&LicenceReference::current()),
            )
            .await
            {
                Ok(_) | Err(PublishRevisionError::Conflict { .. }) => Ok(()),
                Err(error) => Err(format!("revise: {error:?}")),
            }
        }
        _ => {
            let expected = current_language(pool, article).await;
            match change_article_language(
                pool,
                &ArticleLookup::Id(article),
                expected,
                language(tag),
                None,
                actor,
            )
            .await
            {
                Ok(())
                | Err(
                    ChangeArticleAddressError::TranslationExists { .. }
                    | ChangeArticleAddressError::LanguageConflict { .. }
                    | ChangeArticleAddressError::SlugTaken
                    | ChangeArticleAddressError::AccountLimitExceeded(_)
                    | ChangeArticleAddressError::ArticleLimitExceeded(_),
                ) => Ok(()),
                Err(error) => Err(format!("relabel: {error:?}")),
            }
        }
    }
}

async fn assert_consistent_groups(pool: &PgPool) {
    let duplicates: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM (
             SELECT 1 FROM articles
             WHERE translation_group_id IS NOT NULL
             GROUP BY translation_group_id, language
             HAVING count(*) > 1
         ) AS duplicates",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(duplicates, 0);

    let mismatches: i64 = sqlx::query_scalar(
        "WITH memberships AS (
             SELECT article_id, group_id, id, action FROM article_translation_changes
             UNION ALL
             SELECT linked_article_id, group_id, id, 'member' FROM article_translation_changes
             WHERE linked_article_id IS NOT NULL
         ),
         latest AS (
             SELECT DISTINCT ON (article_id) article_id, group_id, action
             FROM memberships
             ORDER BY article_id, id DESC
         )
         SELECT count(*)
         FROM latest
         JOIN articles ON articles.id = latest.article_id
         WHERE articles.translation_group_id IS DISTINCT FROM
             CASE WHEN latest.action = 'unlinked' THEN NULL ELSE latest.group_id END",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(mismatches, 0);

    let without_history: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM articles
         WHERE translation_group_id IS NOT NULL
           AND NOT EXISTS (
               SELECT 1 FROM article_translation_changes
               WHERE group_id = articles.translation_group_id
                 AND (article_id = articles.id OR linked_article_id = articles.id)
           )",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(without_history, 0);

    let sources: (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE action = 'translated'),
                (SELECT count(*) FROM article_revisions
                 WHERE translation_source_revision_id IS NOT NULL)
         FROM article_translation_changes",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(sources.0, sources.1);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_groups_consistent_under_concurrent_changes(pool: PgPool) {
    let mut actors = Vec::new();
    for index in 0..ACTORS {
        actors.push(insert_author(&pool, &format!("actor-{index}")).await);
    }
    let mut articles = Vec::new();
    for index in 0..ARTICLES {
        let tag = LANGUAGES[index % LANGUAGES.len()];
        articles.push(create(&pool, actors[0], tag, &format!("article-{index}")).await);
    }

    let mut workers = JoinSet::new();
    for worker in 0..WORKERS {
        let pool = pool.clone();
        let articles = articles.clone();
        let actors = actors.clone();
        workers.spawn(async move {
            let mut random = Lcg(u64::try_from(worker).unwrap() + 1);
            for operation in 0..OPERATIONS_PER_WORKER {
                let step = worker * OPERATIONS_PER_WORKER + operation;
                run_random_operation(&pool, &mut random, &articles, &actors, step).await?;
            }
            Ok::<(), String>(())
        });
    }
    while let Some(result) = workers.join_next().await {
        result.unwrap().unwrap();
    }

    assert_consistent_groups(&pool).await;
    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM article_translation_changes GROUP BY action ORDER BY action",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(actions, ["linked", "translated", "unlinked"]);
    let languages_changed: i64 =
        sqlx::query_scalar("SELECT count(*) FROM article_language_changes")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(languages_changed > 0);
}

async fn connect_second_instance(pool: &PgPool) -> PgPool {
    PgPool::connect_with((*pool.connect_options()).clone())
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_link_limit_exact_for_parallel_requests_to_two_instances(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let mut pairs = Vec::new();
    for index in 0..6 {
        pairs.push((
            create(&pool, jane, "de", &format!("german-{index}")).await,
            create(&pool, jane, "en", &format!("english-{index}")).await,
        ));
    }
    let filler = create(&pool, jane, "fr", "filler").await;
    sqlx::query(
        "INSERT INTO article_translation_changes
             (id, group_id, action, article_id, linked_article_id, actor_id)
         SELECT gen_random_uuid(), gen_random_uuid(), 'unlinked', $1, NULL, $2
         FROM generate_series(1, $3)",
    )
    .bind(filler)
    .bind(jane)
    .bind(i32::try_from(TRANSLATION_LINK_CHANGES_PER_ACCOUNT).unwrap() - 2)
    .execute(&pool)
    .await
    .unwrap();
    let second = connect_second_instance(&pool).await;

    let mut requests = JoinSet::new();
    for (index, (german, english)) in pairs.into_iter().enumerate() {
        let instance = if index % 2 == 0 {
            pool.clone()
        } else {
            second.clone()
        };
        requests.spawn(async move { link(&instance, jane, german, english).await });
    }
    let mut linked = 0;
    let mut limited = 0;
    while let Some(result) = requests.join_next().await {
        match result.unwrap() {
            Ok(()) => linked += 1,
            Err(LinkTranslationError::LimitExceeded(exceeded)) => {
                assert!(exceeded.retry_after.as_secs() > 0);
                limited += 1;
            }
            Err(error) => panic!("unexpected error {error:?}"),
        }
    }
    assert_eq!((linked, limited), (2, 4));
    second.close().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_competing_translations_of_one_language_once(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let source = create(&pool, jane, "de", "berlin").await;
    let revision = head_revision(&pool, source).await;
    let other = create(&pool, jane, "en", "berlin-english").await;

    let (first, second, linked) = tokio::join!(
        translate(&pool, jane, revision, "en-GB", "berlin"),
        translate(&pool, jane, revision, "en-GB", "berlin-city"),
        link(&pool, jane, other, source),
    );
    linked.unwrap();
    let mut published = Vec::new();
    let mut existing = Vec::new();
    for result in [first, second] {
        match result {
            Ok(article) => published.push(article),
            Err(PublishDraftError::Create(CreateArticleError::TranslationExists { article })) => {
                existing.push(article);
            }
            Err(error) => panic!("unexpected error {error:?}"),
        }
    }
    assert_eq!(published.len(), 1);
    assert_eq!(existing, published);

    let translations = list_article_translations(&pool, &ArticleLookup::Id(source))
        .await
        .unwrap();
    let languages: Vec<&str> = translations
        .translations
        .iter()
        .map(|translation| translation.language.as_str())
        .collect();
    assert_eq!(languages, ["de", "en", "en-GB"]);
    assert_consistent_groups(&pool).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn never_changes_the_source_or_the_history(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let source = create(&pool, jane, "de", "berlin").await;
    let source_revision = head_revision(&pool, source).await;
    let translation = translate(&pool, jane, source_revision, "en", "berlin")
        .await
        .unwrap();
    let root = head_revision(&pool, translation).await;
    publish_revision(
        &pool,
        &ArticleLookup::Id(translation),
        root,
        jane,
        &document("Berlin"),
        &summary(),
        &publishing_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .unwrap();
    let later = head_revision(&pool, translation).await;

    for statement in [
        "UPDATE article_revisions SET translation_source_revision_id = NULL WHERE id = $1",
        "DELETE FROM article_translation_changes WHERE article_id = $1",
        "UPDATE article_translation_changes SET actor_id = actor_id WHERE article_id = $1",
    ] {
        let target = if statement.contains("article_revisions") {
            root.as_uuid()
        } else {
            translation.as_uuid()
        };
        let error = sqlx::query(statement)
            .bind(target)
            .execute(&pool)
            .await
            .unwrap_err();
        assert!(
            matches!(
                database_error_code(&error).as_deref(),
                Some(INTEGRITY_CONSTRAINT_VIOLATION | RESTRICT_VIOLATION)
            ) || error.to_string().contains("immutable"),
            "{statement}: {error}"
        );
    }
    let error = sqlx::query("TRUNCATE article_translation_changes")
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        database_error_code(&error).as_deref(),
        Some(RESTRICT_VIOLATION)
    );

    let error = sqlx::query(
        "INSERT INTO article_revisions
             (id, article_id, parent_revision_id, author_identity_id, summary, schema_version,
              document, translation_source_revision_id)
         SELECT $1, article_id, id, author_identity_id, '', 1, document, $3
         FROM article_revisions WHERE id = $2",
    )
    .bind(Uuid::now_v7())
    .bind(later)
    .bind(source_revision)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        database_error_code(&error).as_deref(),
        Some(CHECK_VIOLATION)
    );

    let draft = create_draft(
        &pool,
        jane,
        DraftTarget::Translation {
            source_revision_id: source_revision,
            slug: None,
            language: language("fr"),
            text_kind: None,
        },
        document_value("Berlin"),
        RedactionGeneration::default(),
        &draft_limits(),
    )
    .await
    .unwrap();
    let error = sqlx::query(
        "UPDATE article_drafts SET translation_source_revision_id = $2 WHERE draft_id = $1",
    )
    .bind(draft.metadata.id)
    .bind(later)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        database_error_code(&error).as_deref(),
        Some(INTEGRITY_CONSTRAINT_VIOLATION)
    );

    unlink_article_translation(
        &pool,
        &ArticleLookup::Id(translation),
        stored_group(&pool, translation).await.unwrap(),
        jane,
    )
    .await
    .unwrap();
    for revision in [root, later] {
        let found = read_revision(&pool, &ArticleLookup::Id(translation), revision)
            .await
            .unwrap();
        let translation_source = found.translation_source.unwrap();
        assert_eq!(translation_source.article_id, source);
        assert_eq!(translation_source.revision_id, source_revision);
        assert_eq!(translation_source.title, "berlin");
    }
}

#[sqlx::test(migrations = false)]
async fn adds_translations_without_changing_existing_articles(pool: PgPool) {
    apply_migrations_before(&pool, TRANSLATIONS_MIGRATION).await;
    let jane = IdentityId::generate();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', 'jane')")
        .bind(jane)
        .execute(&pool)
        .await
        .unwrap();
    let mut expected = HashMap::new();
    for index in 0..3 {
        let article = Uuid::now_v7();
        insert_undetermined_article(
            &pool,
            article,
            jane,
            &format!("article-{index}"),
            "Rhemon",
            &document_value("Rhemon"),
        )
        .await;
        expected.insert(article, stored_article(&pool, article).await);
    }
    let queued: i64 = sqlx::query_scalar("SELECT count(*) FROM article_search_outbox")
        .fetch_one(&pool)
        .await
        .unwrap();

    apply_all_migrations(&pool).await;

    for (article, before) in &expected {
        assert_eq!(&stored_article(&pool, *article).await, before);
        assert_eq!(stored_group(&pool, ArticleId::from(*article)).await, None);
        let found = read_article(&pool, &ArticleLookup::Id(ArticleId::from(*article)))
            .await
            .unwrap();
        assert_eq!(found.translation_source, None);
    }
    let queued_after: i64 = sqlx::query_scalar("SELECT count(*) FROM article_search_outbox")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(queued_after, queued);
    assert_eq!(history_rows(&pool).await, 0);
}

async fn stored_article(pool: &PgPool, article: Uuid) -> String {
    sqlx::query_scalar(
        "SELECT concat_ws('|', articles.slug, articles.language, articles.title,
                          articles.search_version, articles.updated_at,
                          article_revisions.id, md5(article_revisions.document::text))
         FROM articles
         JOIN article_revisions ON article_revisions.id = articles.head_revision_id
         WHERE articles.id = $1",
    )
    .bind(article)
    .fetch_one(pool)
    .await
    .unwrap()
}

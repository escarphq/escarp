// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[path = "common/migrations.rs"]
mod migrations;
#[path = "common/undetermined_articles.rs"]
mod undetermined_articles;

use std::{borrow::Cow, time::Duration};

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
use rhemon_api::licences::LicenceReference;
use rhemon_api::{
    accounts::IdentityId,
    app::build_router,
    articles::{
        ADDRESS_CHANGES_PER_ACCOUNT, ADDRESS_CLAIMS_PER_ARTICLE, AddressChangeReason,
        ArticleAddressChange, ArticleId, ArticleLookup, ArticleRevision, ArticleSlug,
        ArticleSlugChange, ChangeArticleAddressError, CreateArticleError, FindArticleError,
        PageSize, PublishedRevision, PublishingLimits, RevisionSummary, TextKind,
        change_article_language, change_article_slug, create_article, find_article,
        list_article_address_changes, publish_revision,
    },
    client_ip::TrustedProxies,
    config::{ArticleConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig},
    content_language::ContentLanguage,
    state::AppState,
};
use rhemon_core::document::Document;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use undetermined_articles::insert_undetermined_article;
use uuid::Uuid;

const ARTICLE_ADDRESSES_MIGRATION: i64 = 20_261_220_130_000;
const CHECK_VIOLATION: &str = "23514";
const FOREIGN_KEY_VIOLATION: &str = "23503";
const RESTRICT_VIOLATION: &str = "23001";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const HOUR: Duration = Duration::from_secs(60 * 60);

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";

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

fn document(title: &str) -> Document {
    Document::from_value(json!({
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
    }))
    .unwrap()
}

fn slug(input: &str) -> ArticleSlug {
    ArticleSlug::parse(input).unwrap()
}

fn language(input: &str) -> ContentLanguage {
    ContentLanguage::parse(input).unwrap()
}

fn lookup(input: &str) -> ArticleLookup {
    ArticleLookup::parse(input).unwrap()
}

fn summary() -> RevisionSummary {
    RevisionSummary::parse("").unwrap()
}

fn publishing_limits() -> PublishingLimits {
    PublishingLimits::from(&ArticleConfig::default())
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

async fn try_create(
    pool: &PgPool,
    author: IdentityId,
    tag: &str,
    article_slug: &str,
) -> Result<PublishedRevision, CreateArticleError> {
    create_article(
        pool,
        author,
        &slug(article_slug),
        language(tag),
        TextKind::Article,
        &document("Rhemon"),
        &summary(),
        &publishing_limits(),
        Some(&LicenceReference::current()),
    )
    .await
}

async fn create(
    pool: &PgPool,
    author: IdentityId,
    tag: &str,
    article_slug: &str,
) -> PublishedRevision {
    try_create(pool, author, tag, article_slug).await.unwrap()
}

async fn insert_undetermined(pool: &PgPool, author: IdentityId, article_slug: &str) -> ArticleId {
    let article = ArticleId::generate();
    insert_undetermined_article(
        pool,
        article.as_uuid(),
        author,
        article_slug,
        "Rhemon",
        &serde_json::to_value(document("Rhemon")).unwrap(),
    )
    .await;
    article
}

fn slug_change(expected: &str, next: &str) -> ArticleSlugChange {
    ArticleSlugChange {
        expected: slug(expected),
        slug: slug(next),
        reason: AddressChangeReason::parse("Clearer address").unwrap(),
    }
}

async fn rename(
    pool: &PgPool,
    article: ArticleId,
    tag: &str,
    expected: &str,
    next: &str,
    actor: IdentityId,
) -> Result<(), ChangeArticleAddressError> {
    change_article_slug(
        pool,
        &ArticleLookup::Id(article),
        language(tag),
        &slug_change(expected, next),
        actor,
    )
    .await
}

async fn relabel(
    pool: &PgPool,
    article: ArticleId,
    expected: &str,
    next: &str,
    actor: IdentityId,
) -> Result<(), ChangeArticleAddressError> {
    change_article_language(
        pool,
        &ArticleLookup::Id(article),
        language(expected),
        language(next),
        None,
        actor,
    )
    .await
}

async fn find(pool: &PgPool, address: &str) -> ArticleRevision {
    read_article(pool, &lookup(address)).await.unwrap()
}

async fn current_address(pool: &PgPool, article: ArticleId) -> String {
    let article = read_article(pool, &ArticleLookup::Id(article))
        .await
        .unwrap();
    format!("{}:{}", article.language.as_str(), article.slug)
}

async fn address_changes(pool: &PgPool, article: ArticleId) -> Vec<ArticleAddressChange> {
    list_article_address_changes(
        pool,
        &ArticleLookup::Id(article),
        None,
        PageSize::new(100).unwrap(),
    )
    .await
    .unwrap()
    .changes
}

async fn counts(pool: &PgPool) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM article_addresses),
                (SELECT count(*) FROM article_address_changes),
                (SELECT count(*) FROM article_language_changes)",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn insert_german_with_bare_address(
    pool: &PgPool,
    author: IdentityId,
    article_slug: &str,
) -> ArticleId {
    let article = insert_undetermined(pool, author, article_slug).await;
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO article_addresses (language, slug, article_id) VALUES ('de', $1, $2)")
        .bind(article_slug)
        .bind(article)
        .execute(&mut *transaction)
        .await
        .unwrap();
    sqlx::query("UPDATE articles SET language = 'de' WHERE id = $1")
        .bind(article)
        .execute(&mut *transaction)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    article
}

async fn insert_recorded_changes(
    pool: &PgPool,
    article: ArticleId,
    actor: IdentityId,
    count: u32,
    claims_address: bool,
    age: Duration,
) {
    sqlx::query(
        "INSERT INTO article_address_changes
             (id, article_id, previous_language, previous_slug, language, slug, claims_address,
              actor_id, created_at)
         SELECT gen_random_uuid(), $1, 'und', slug, language, slug, $4, $2,
                now() - make_interval(secs => $5)
         FROM articles, generate_series(1, $3)
         WHERE id = $1",
    )
    .bind(article)
    .bind(actor)
    .bind(i32::try_from(count).unwrap())
    .bind(claims_address)
    .bind(age.as_secs_f64())
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_addresses_unique_per_language(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let mut articles = Vec::new();
    for tag in ["de", "de-AT", "en", "zh-Hant"] {
        articles.push((tag, create(&pool, jane, tag, "berlin").await.article_id));
    }

    for (tag, article) in &articles {
        let found = find(&pool, &format!("{}:berlin", tag.to_lowercase())).await;
        assert_eq!(found.article_id, *article);
        assert_eq!(found.language, language(tag));
        assert!(matches!(
            try_create(&pool, jane, tag, "berlin").await,
            Err(CreateArticleError::SlugTaken)
        ));
    }
    for missing in ["berlin", "und:berlin", "fr:berlin"] {
        assert!(matches!(
            read_article(&pool, &lookup(missing)).await,
            Err(FindArticleError::NotFound)
        ));
    }
    assert!(matches!(
        try_create(&pool, jane, "und", "berlin").await,
        Err(CreateArticleError::LanguageRequired)
    ));
    assert_eq!(counts(&pool).await, (4, 0, 0));
}

#[sqlx::test(migrations = "../migrations")]
async fn resolves_every_earlier_address_directly(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let article = insert_undetermined(&pool, jane, "berlin").await;

    relabel(&pool, article, "und", "de", jane).await.unwrap();
    rename(&pool, article, "de", "berlin", "berlin-stadt", jane)
        .await
        .unwrap();
    for (from, to) in [("de", "en"), ("en", "de"), ("de", "en"), ("en", "de")] {
        relabel(&pool, article, from, to, jane).await.unwrap();
    }
    rename(&pool, article, "de", "berlin-stadt", "berlin", jane)
        .await
        .unwrap();

    for earlier in ["berlin", "de:berlin", "de:berlin-stadt", "en:berlin-stadt"] {
        let found = find(&pool, earlier).await;
        assert_eq!(found.article_id, article, "{earlier}");
        assert_eq!(found.slug, "berlin", "{earlier}");
        assert_eq!(found.language, language("de"), "{earlier}");
    }
    let claims: Vec<bool> =
        sqlx::query_scalar("SELECT claims_address FROM article_address_changes ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(claims, [true, true, true, false, false, false, false]);
    assert_eq!(counts(&pool).await, (4, 7, 5));
}

#[sqlx::test(migrations = "../migrations")]
async fn never_gives_an_earlier_address_to_another_article(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let first = create(&pool, jane, "de", "berlin").await.article_id;
    let second = create(&pool, jane, "de", "hamburg").await.article_id;
    let english = create(&pool, jane, "en", "hamburg").await.article_id;
    rename(&pool, first, "de", "berlin", "berlin-stadt", jane)
        .await
        .unwrap();
    let before = counts(&pool).await;

    assert!(matches!(
        try_create(&pool, jane, "de", "berlin").await,
        Err(CreateArticleError::SlugTaken)
    ));
    for taken in ["berlin", "berlin-stadt"] {
        assert!(matches!(
            rename(&pool, second, "de", "hamburg", taken, jane).await,
            Err(ChangeArticleAddressError::SlugTaken)
        ));
    }
    assert!(matches!(
        relabel(&pool, english, "en", "de", jane).await,
        Err(ChangeArticleAddressError::SlugTaken)
    ));

    assert_eq!(current_address(&pool, second).await, "de:hamburg");
    assert_eq!(current_address(&pool, english).await, "en:hamburg");
    assert_eq!(counts(&pool).await, before);
    rename(&pool, first, "de", "berlin-stadt", "berlin", jane)
        .await
        .unwrap();
    assert_eq!(current_address(&pool, first).await, "de:berlin");
}

#[sqlx::test(migrations = "../migrations")]
async fn changes_language_and_slug_together_or_not_at_all(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let article = insert_undetermined(&pool, jane, "munich").await;
    create(&pool, jane, "de", "taken").await;
    let change = |next: &'static str| {
        let pool = pool.clone();
        async move {
            change_article_language(
                &pool,
                &ArticleLookup::Id(article),
                language("und"),
                language("de"),
                Some(&slug_change("munich", next)),
                jane,
            )
            .await
        }
    };

    let before = counts(&pool).await;
    assert!(matches!(
        change("taken").await,
        Err(ChangeArticleAddressError::SlugTaken)
    ));
    assert_eq!(current_address(&pool, article).await, "und:munich");
    assert_eq!(counts(&pool).await, before);

    change("muenchen").await.unwrap();
    change("muenchen").await.unwrap();

    assert_eq!(current_address(&pool, article).await, "de:muenchen");
    assert_eq!(
        counts(&pool).await,
        (before.0 + 1, before.1 + 1, before.2 + 1)
    );
    let changes = address_changes(&pool, article).await;
    assert_eq!(changes[0].previous_language, ContentLanguage::UNDETERMINED);
    assert_eq!(changes[0].previous_slug.as_deref(), Some("munich"));
    assert_eq!(changes[0].language, language("de"));
    assert_eq!(changes[0].slug.as_deref(), Some("muenchen"));
    assert_eq!(changes[0].reason.as_deref(), Some("Clearer address"));
    assert_eq!(changes[0].actor_username.as_deref(), Some("jane"));
    assert!(matches!(
        read_article(&pool, &lookup("de:munich")).await,
        Err(FindArticleError::NotFound)
    ));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_outdated_address_changes(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let article = create(&pool, jane, "de", "berlin").await.article_id;
    let undetermined = insert_undetermined(&pool, jane, "hamburg").await;
    create(&pool, jane, "de", "taken").await;
    let before = counts(&pool).await;

    for next in ["berlin-stadt", "taken"] {
        assert!(matches!(
            rename(&pool, article, "en", "outdated", next, jane).await,
            Err(ChangeArticleAddressError::LanguageConflict { current }) if current == language("de")
        ));
        assert!(matches!(
            rename(&pool, article, "de", "outdated", next, jane).await,
            Err(ChangeArticleAddressError::SlugConflict { current }) if current == "berlin"
        ));
    }
    assert!(matches!(
        rename(&pool, undetermined, "und", "hamburg", "hansestadt", jane).await,
        Err(ChangeArticleAddressError::LanguageRequired)
    ));
    assert!(matches!(
        rename(&pool, ArticleId::generate(), "de", "a", "b", jane).await,
        Err(ChangeArticleAddressError::NotFound)
    ));
    rename(&pool, article, "en", "outdated", "berlin", jane)
        .await
        .unwrap();

    assert_eq!(counts(&pool).await, before);
    assert_eq!(current_address(&pool, article).await, "de:berlin");
    assert_eq!(current_address(&pool, undetermined).await, "und:hamburg");
}

async fn article_state(pool: &PgPool) -> (Uuid, String, i64, i64, i64) {
    sqlx::query_as(
        "SELECT head_revision_id, updated_at::text, search_version,
                (SELECT count(*) FROM article_revisions),
                (SELECT count(*) FROM article_search_outbox)
         FROM articles",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn slug_changes_and_revisions_do_not_affect_each_other(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let created = create(&pool, jane, "de", "berlin").await;
    sqlx::raw_sql(
        "UPDATE articles SET updated_at = '2000-01-01 00:00:00+00';
         DELETE FROM article_search_outbox",
    )
    .execute(&pool)
    .await
    .unwrap();
    let before = article_state(&pool).await;

    rename(&pool, created.article_id, "de", "berlin", "stadt", jane)
        .await
        .unwrap();
    assert_eq!(article_state(&pool).await, before);

    publish_revision(
        &pool,
        &lookup("de:berlin"),
        created.revision_id,
        jane,
        &document("Another title"),
        &summary(),
        &publishing_limits(),
        Some(&LicenceReference::current()),
    )
    .await
    .unwrap();
    let current = find(&pool, "de:stadt").await;
    assert_eq!(current.title, "Another title");
    assert_eq!(current.slug, "stadt");
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_new_addresses_per_article_across_accounts(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let article = create(&pool, jane, "de", "berlin").await.article_id;
    let other = create(&pool, jane, "de", "hamburg").await.article_id;
    let mut current = "berlin".to_owned();
    for number in 1..=ADDRESS_CLAIMS_PER_ARTICLE {
        let next = format!("berlin-{number}");
        let actor = if number % 2 == 0 { jane } else { john };
        rename(&pool, article, "de", &current, &next, actor)
            .await
            .unwrap();
        current = next;
    }
    let before = counts(&pool).await;

    for actor in [jane, john] {
        let result = rename(&pool, article, "de", &current, "berlin-new", actor).await;
        let Err(ChangeArticleAddressError::ArticleLimitExceeded(exceeded)) = result else {
            panic!("the article limit must apply to every account: {result:?}");
        };
        assert!(exceeded.retry_after > DAY - HOUR);
        assert!(exceeded.retry_after <= DAY);
        assert!(matches!(
            relabel(&pool, article, "de", "en", actor).await,
            Err(ChangeArticleAddressError::ArticleLimitExceeded(_))
        ));
    }
    assert!(matches!(
        rename(&pool, article, "de", &current, "hamburg", jane).await,
        Err(ChangeArticleAddressError::SlugTaken)
    ));
    assert_eq!(counts(&pool).await, before);

    rename(&pool, article, "de", &current, "berlin", jane)
        .await
        .unwrap();
    rename(&pool, other, "de", "hamburg", "hansestadt", jane)
        .await
        .unwrap();
    assert_eq!(current_address(&pool, article).await, "de:berlin");
}

#[sqlx::test(migrations = "../migrations")]
async fn counts_only_claims_of_the_last_day_against_the_article(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let article = insert_german_with_bare_address(&pool, jane, "berlin").await;
    let limit = ADDRESS_CLAIMS_PER_ARTICLE;
    insert_recorded_changes(&pool, article, jane, limit, true, DAY + HOUR).await;
    insert_recorded_changes(&pool, article, jane, limit, false, DAY / 2).await;
    insert_recorded_changes(&pool, article, jane, limit - 1, true, DAY / 2).await;

    rename(&pool, article, "de", "berlin", "stadt", john)
        .await
        .unwrap();
    let result = rename(&pool, article, "de", "stadt", "hauptstadt", john).await;
    let Err(ChangeArticleAddressError::ArticleLimitExceeded(exceeded)) = result else {
        panic!("the article must have reached its limit: {result:?}");
    };
    assert!(exceeded.retry_after <= DAY / 2);
    assert!(exceeded.retry_after > DAY / 2 - HOUR);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_changes_per_account_across_articles(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let article = insert_german_with_bare_address(&pool, jane, "berlin").await;
    let other = create(&pool, jane, "de", "hamburg").await.article_id;
    let limit = ADDRESS_CHANGES_PER_ACCOUNT;
    insert_recorded_changes(&pool, article, jane, limit, false, DAY + HOUR).await;
    insert_recorded_changes(&pool, article, jane, limit - 2, false, DAY / 2).await;

    for (from, to) in [("hamburg", "hansestadt"), ("hansestadt", "hamburg")] {
        rename(&pool, other, "de", from, to, jane).await.unwrap();
    }
    let before = counts(&pool).await;
    for result in [
        rename(&pool, other, "de", "hamburg", "hansestadt", jane).await,
        relabel(&pool, other, "de", "en", jane).await,
    ] {
        let Err(ChangeArticleAddressError::AccountLimitExceeded(exceeded)) = result else {
            panic!("the account must have reached its limit: {result:?}");
        };
        assert!(exceeded.retry_after <= DAY / 2);
        assert!(exceeded.retry_after > DAY / 2 - HOUR);
    }
    rename(&pool, other, "de", "hamburg", "hamburg", jane)
        .await
        .unwrap();
    assert!(matches!(
        rename(&pool, other, "de", "outdated", "hansestadt", jane).await,
        Err(ChangeArticleAddressError::SlugConflict { .. })
    ));
    assert_eq!(counts(&pool).await, before);

    rename(&pool, other, "de", "hamburg", "hansestadt", john)
        .await
        .unwrap();
}

async fn connect_second_instance(pool: &PgPool) -> PgPool {
    PgPool::connect_with((*pool.connect_options()).clone())
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_account_limit_exact_for_parallel_requests_to_two_instances(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let recorded = insert_german_with_bare_address(&pool, jane, "recorded").await;
    let remaining = 3;
    let used = ADDRESS_CHANGES_PER_ACCOUNT - remaining;
    insert_recorded_changes(&pool, recorded, jane, used, false, DAY / 2).await;
    let instances = [pool.clone(), connect_second_instance(&pool).await];

    let mut changes = Vec::new();
    for number in 0..8 {
        let (from, to) = (format!("article-{number}"), format!("renamed-{number}"));
        let article = create(&pool, jane, "de", &from).await.article_id;
        changes.push((instances[number % 2].clone(), article, from, to));
    }
    let changes: Vec<_> = changes
        .into_iter()
        .map(|(pool, article, from, to)| {
            tokio::spawn(async move { rename(&pool, article, "de", &from, &to, jane).await })
        })
        .collect();
    let mut succeeded = 0;
    for change in changes {
        match change.await.unwrap() {
            Ok(()) => succeeded += 1,
            Err(ChangeArticleAddressError::AccountLimitExceeded(_)) => {}
            Err(error) => panic!("unexpected error: {error:?}"),
        }
    }

    assert_eq!(succeeded, remaining);
    assert_eq!(
        counts(&pool).await.1,
        i64::from(ADDRESS_CHANGES_PER_ACCOUNT)
    );
    instances[1].close().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_article_limit_exact_for_parallel_requests_to_two_instances(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let article = insert_german_with_bare_address(&pool, jane, "berlin").await;
    let claimed = ADDRESS_CLAIMS_PER_ARTICLE - 1;
    insert_recorded_changes(&pool, article, jane, claimed, true, DAY / 2).await;
    let instances = [pool.clone(), connect_second_instance(&pool).await];

    let mut changes = Vec::new();
    for number in 0..8 {
        let actor = insert_author(&pool, &format!("account-{number}")).await;
        changes.push((
            instances[number % 2].clone(),
            actor,
            format!("berlin-{number}"),
        ));
    }
    let changes: Vec<_> = changes
        .into_iter()
        .map(|(pool, actor, next)| {
            tokio::spawn(async move {
                let mut current = "berlin".to_owned();
                loop {
                    match rename(&pool, article, "de", &current, &next, actor).await {
                        Err(ChangeArticleAddressError::SlugConflict { current: changed }) => {
                            current = changed;
                        }
                        result => return result,
                    }
                }
            })
        })
        .collect();
    let mut succeeded = 0;
    for change in changes {
        match change.await.unwrap() {
            Ok(()) => succeeded += 1,
            Err(ChangeArticleAddressError::ArticleLimitExceeded(_)) => {}
            Err(error) => panic!("unexpected error: {error:?}"),
        }
    }

    assert_eq!(succeeded, 1);
    assert_eq!(counts(&pool).await.0, 3);
    instances[1].close().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn gives_a_contested_address_to_exactly_one_article(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let alice = insert_author(&pool, "alice").await;

    for round in 0..4 {
        let (contested, other) = (format!("contested-{round}"), format!("other-{round}"));
        let german = create(&pool, jane, "de", &other).await.article_id;
        let english = create(&pool, jane, "en", &contested).await.article_id;

        let (renamed, relabeled, created) = tokio::join!(
            rename(&pool, german, "de", &other, &contested, jane),
            relabel(&pool, english, "en", "de", john),
            try_create(&pool, alice, "de", &contested),
        );

        let winners = [renamed.is_ok(), relabeled.is_ok(), created.is_ok()];
        assert_eq!(winners.iter().filter(|won| **won).count(), 1, "{round}");
        for error in [renamed.err(), relabeled.err()].into_iter().flatten() {
            assert!(matches!(error, ChangeArticleAddressError::SlugTaken));
        }
        if let Err(error) = created {
            assert!(matches!(error, CreateArticleError::SlugTaken));
        }
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_publications_and_address_changes_keep_both_results(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let mut head = create(&pool, jane, "de", "berlin").await;
    let article = head.article_id;
    let first_address = lookup("de:berlin");

    for (from, to) in [
        ("berlin", "stadt"),
        ("stadt", "hauptstadt"),
        ("hauptstadt", "berlin"),
    ] {
        let (edited, text, limits) = (document(to), summary(), publishing_limits());
        let licence = LicenceReference::current();
        let (published, renamed) = tokio::join!(
            publish_revision(
                &pool,
                &first_address,
                head.revision_id,
                jane,
                &edited,
                &text,
                &limits,
                Some(&licence)
            ),
            rename(&pool, article, "de", from, to, john),
        );
        renamed.unwrap();
        head = published.unwrap();
        let current = find(&pool, "de:berlin").await;
        assert_eq!(current.revision.id, head.revision_id);
        assert_eq!(current.title, to);
        assert_eq!(current.slug, to);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn never_changes_or_removes_addresses_and_their_history(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let article = create(&pool, jane, "de", "berlin").await.article_id;
    let other = create(&pool, jane, "de", "hamburg").await.article_id;
    rename(&pool, article, "de", "berlin", "stadt", jane)
        .await
        .unwrap();

    for statement in [
        "UPDATE article_addresses SET slug = 'moved' WHERE slug = 'berlin'",
        "DELETE FROM article_addresses",
        "TRUNCATE article_addresses CASCADE",
        "UPDATE article_address_changes SET reason = 'Other'",
        "DELETE FROM article_address_changes",
        "TRUNCATE article_address_changes",
    ] {
        let error = sqlx::raw_sql(statement).execute(&pool).await.unwrap_err();
        assert_eq!(
            database_error_code(&error).as_deref(),
            Some(RESTRICT_VIOLATION),
            "{statement}"
        );
    }
    for foreign_or_unknown in ["berlin", "unknown"] {
        let error = sqlx::query("UPDATE articles SET slug = $1 WHERE id = $2")
            .bind(foreign_or_unknown)
            .bind(other)
            .execute(&pool)
            .await
            .unwrap_err();
        assert_eq!(
            database_error_code(&error).as_deref(),
            Some(FOREIGN_KEY_VIOLATION)
        );
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn the_history_requires_a_reason_exactly_for_new_slugs(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let article = create(&pool, jane, "de", "berlin").await.article_id;
    rename(&pool, article, "de", "berlin", "stadt", jane)
        .await
        .unwrap();
    relabel(&pool, article, "de", "en", jane).await.unwrap();

    let too_long = "a".repeat(201);
    for (next_slug, reason) in [
        ("stadt", None),
        ("stadt", Some("")),
        ("stadt", Some(too_long.as_str())),
        ("berlin", Some("Nothing changes")),
    ] {
        let error = sqlx::query(
            "INSERT INTO article_address_changes
                 (id, article_id, previous_language, previous_slug, language, slug,
                  claims_address, reason, actor_id)
             VALUES (gen_random_uuid(), $1, 'de', 'berlin', 'de', $2, false, $3, $4)",
        )
        .bind(article)
        .bind(next_slug)
        .bind(reason)
        .bind(jane)
        .execute(&pool)
        .await
        .unwrap_err();
        assert_eq!(
            database_error_code(&error).as_deref(),
            Some(CHECK_VIOLATION),
            "{next_slug} {reason:?}"
        );
    }
    let reasons: Vec<Option<String>> = address_changes(&pool, article)
        .await
        .into_iter()
        .map(|change| change.reason)
        .collect();
    assert_eq!(reasons, [None, Some("Clearer address".to_owned())]);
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
async fn lets_only_responses_to_the_current_address_be_reused(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let created = create(&pool, jane, "de", "berlin").await;
    let article = created.article_id.as_uuid();
    let router = router(pool.clone());
    let endpoints = [
        ("article", String::new()),
        ("revisions", "/revisions".to_owned()),
        (
            "revision",
            format!("/revisions/{}", created.revision_id.as_uuid()),
        ),
        ("language changes", "/language-changes".to_owned()),
        ("address changes", "/address-changes".to_owned()),
        (
            "language and address changes",
            "/language-address-changes".to_owned(),
        ),
    ];

    let mut current = "de";
    for next in ["en", "de", "en", "de"] {
        relabel(&pool, created.article_id, current, next, jane)
            .await
            .unwrap();
        let uppercase = current.to_uppercase();
        for (endpoint, suffix) in &endpoints {
            for (requested, address, cache_control) in [
                (
                    "current address",
                    format!("{next}:berlin"),
                    "public, max-age=60",
                ),
                (
                    "encoded current address",
                    format!("{next}%3Aberlin"),
                    "public, max-age=60",
                ),
                ("identifier", article.to_string(), "public, no-cache"),
                (
                    "earlier address",
                    format!("{current}:berlin"),
                    "public, no-cache",
                ),
                (
                    "encoded earlier address",
                    format!("{uppercase}%3aberlin"),
                    "public, no-cache",
                ),
            ] {
                let path = format!("/api/v1/articles/{address}{suffix}");
                let context = format!("{endpoint} by {requested}");
                let response = get(&router, &path, None).await;
                assert_eq!(response.status, StatusCode::OK, "{context}");
                assert_eq!(response.headers[CACHE_CONTROL], cache_control, "{context}");
                assert_eq!(response.body["id"], json!(article), "{context}");
                assert_eq!(response.body["language"], next, "{context}");
                assert_eq!(response.body["slug"], "berlin", "{context}");

                let tag = response.headers[ETAG].to_str().unwrap();
                let unchanged = get(&router, &path, Some(tag)).await;
                assert_eq!(unchanged.status, StatusCode::NOT_MODIFIED, "{context}");
                assert_eq!(unchanged.headers[CACHE_CONTROL], cache_control, "{context}");
            }
        }
        current = next;
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_the_address_history_in_pages(pool: PgPool) {
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let article = create(&pool, jane, "de", "berlin").await.article_id;
    let other = create(&pool, jane, "de", "hamburg").await.article_id;
    rename(&pool, article, "de", "berlin", "stadt", jane)
        .await
        .unwrap();
    rename(&pool, other, "de", "hamburg", "hansestadt", jane)
        .await
        .unwrap();
    relabel(&pool, article, "de", "en", john).await.unwrap();
    rename(&pool, article, "en", "stadt", "city", jane)
        .await
        .unwrap();
    let router = router(pool);
    let path = "/api/v1/articles/en:city/address-changes";

    let first = get(&router, &format!("{path}?limit=2"), None).await;
    assert_eq!(first.status, StatusCode::OK);
    let newest = &first.body["changes"][0];
    assert_eq!(
        newest,
        &json!({
            "id": newest["id"],
            "previous_language": "en",
            "previous_address_id": newest["previous_address_id"],
            "previous_slug": "stadt",
            "language": "en",
            "address_id": newest["address_id"],
            "slug": "city",
            "reason": "Clearer address",
            "reason_redacted": false,
            "changed_by": { "id": jane.as_uuid(), "username": "jane", "kind": "bot" },
            "created_at": newest["created_at"]
        })
    );
    assert!(newest["created_at"].as_str().unwrap().ends_with('Z'));
    assert_eq!(first.body["changes"][1]["reason"], Value::Null);
    assert_eq!(first.body["changes"][1]["changed_by"]["username"], "john");
    assert_eq!(first.body["changes"][1]["changed_by"]["kind"], "bot");
    assert_eq!(first.body["next_cursor"], first.body["changes"][1]["id"]);

    let cursor = first.body["next_cursor"].as_str().unwrap();
    let last = get(&router, &format!("{path}?limit=2&cursor={cursor}"), None).await;
    assert_eq!(last.body["changes"].as_array().unwrap().len(), 1);
    assert_eq!(last.body["changes"][0]["previous_slug"], "berlin");
    assert_eq!(last.body["next_cursor"], Value::Null);

    for (query, code) in [
        ("?cursor=1", "invalid_cursor"),
        ("?limit=0", "invalid_limit"),
        ("?limit=1&limit=2", "invalid_query"),
    ] {
        let invalid = get(&router, &format!("{path}{query}"), None).await;
        assert_eq!(invalid.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(invalid.body["error"]["code"], code, "{query}");
    }
    for missing in ["de:missing", "xx:city", "city"] {
        let path = format!("/api/v1/articles/{missing}/address-changes");
        let response = get(&router, &path, None).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{missing}");
    }
}

async fn insert_article_before_addresses(
    pool: &PgPool,
    author: IdentityId,
    tag: &str,
    article_slug: &str,
) -> ArticleId {
    let article = ArticleId::generate();
    let revision = Uuid::now_v7();
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO articles (id, slug, language, title, head_revision_id, updated_at)
         VALUES ($1, $2, $3, 'Rhemon', $4, '2026-12-19 10:00:00+00')",
    )
    .bind(article)
    .bind(article_slug)
    .bind(tag)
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
    .bind(serde_json::to_value(document("Rhemon")).unwrap())
    .execute(&mut *transaction)
    .await
    .unwrap();
    transaction.commit().await.unwrap();
    article
}

async fn stored_articles(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT concat_ws('|', 'article', id, slug, language, title, head_revision_id,
                          search_version, random_key, created_at, updated_at)
         FROM articles
         UNION ALL
         SELECT concat_ws('|', 'outbox', article_id, search_version, available_at)
         FROM article_search_outbox
         UNION ALL
         SELECT concat_ws('|', 'language', id, article_id, previous_language, language, actor_id,
                          created_at)
         FROM article_language_changes
         UNION ALL
         SELECT concat_ws('|', 'draft', draft_id, kind, owner_id, article_id, base_revision_id,
                          proposed_slug, language)
         FROM article_drafts
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn insert_language_changes_before_addresses(
    pool: &PgPool,
    article: ArticleId,
    actor: IdentityId,
) {
    for (previous, language) in [("und", "en"), ("en", "de")] {
        sqlx::query(
            "INSERT INTO article_language_changes
                 (id, article_id, previous_language, language, actor_id)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(article)
        .bind(previous)
        .bind(language)
        .bind(actor)
        .execute(pool)
        .await
        .unwrap();
    }
}

async fn listed_changes(router: &Router, path: &str) -> Vec<Value> {
    get(router, path, None).await.body["changes"]
        .as_array()
        .unwrap()
        .clone()
}

fn transitions(changes: &[Value]) -> Vec<String> {
    changes
        .iter()
        .map(|change| {
            let address = |language: &str, slug: &str| {
                let language = change[language].as_str().unwrap();
                change[slug]
                    .as_str()
                    .map_or(language.to_owned(), |slug| format!("{language}:{slug}"))
            };
            format!(
                "{} {}",
                address("previous_language", "previous_slug"),
                address("language", "slug")
            )
        })
        .collect()
}

#[sqlx::test(migrations = false)]
async fn combines_language_and_address_changes_without_repeating_any(pool: PgPool) {
    apply_migrations_before(&pool, ARTICLE_ADDRESSES_MIGRATION).await;
    let jane = insert_author(&pool, "jane").await;
    let john = insert_author(&pool, "john").await;
    let article = insert_article_before_addresses(&pool, jane, "de", "berlin").await;
    let untouched = insert_article_before_addresses(&pool, jane, "de", "wien").await;
    for article in [article, untouched] {
        insert_language_changes_before_addresses(&pool, article, jane).await;
    }
    apply_all_migrations(&pool).await;

    relabel(&pool, article, "de", "en", john).await.unwrap();
    rename(&pool, article, "en", "berlin", "city", jane)
        .await
        .unwrap();
    change_article_language(
        &pool,
        &ArticleLookup::Id(article),
        language("en"),
        language("de"),
        Some(&slug_change("city", "stadt")),
        jane,
    )
    .await
    .unwrap();
    relabel(&pool, article, "de", "en", jane).await.unwrap();

    let router = router(pool);
    let article_path = "/api/v1/articles/en:stadt";
    let path = format!("{article_path}/language-address-changes");
    let changes = listed_changes(&router, &path).await;
    assert_eq!(
        transitions(&changes),
        [
            "de:stadt en:stadt",
            "en:city de:stadt",
            "en:berlin en:city",
            "de:berlin en:berlin",
            "en de",
            "und en",
        ]
    );
    let reasons: Vec<Option<&str>> = changes
        .iter()
        .map(|change| change["reason"].as_str())
        .collect();
    let given = Some("Clearer address");
    assert_eq!(reasons, [None, given, given, None, None, None]);
    assert_eq!(changes[3]["changed_by"]["username"], "john");
    assert_eq!(changes[3]["changed_by"]["kind"], "bot");
    assert_eq!(
        changes[5],
        json!({
            "id": changes[5]["id"],
            "kind": "address",
            "previous_language": "und",
            "previous_address_id": null,
            "previous_slug": null,
            "language": "en",
            "address_id": null,
            "slug": null,
            "reason": null,
            "reason_redacted": false,
            "changed_by": { "id": jane.as_uuid(), "username": "jane", "kind": "bot" },
            "created_at": changes[5]["created_at"]
        })
    );

    let mut paged = Vec::new();
    let mut query = "?limit=1".to_owned();
    loop {
        let page = get(&router, &format!("{path}{query}"), None).await;
        assert_eq!(page.status, StatusCode::OK);
        paged.extend(page.body["changes"].as_array().unwrap().clone());
        let Some(cursor) = page.body["next_cursor"].as_str() else {
            break;
        };
        query = format!("?limit=1&cursor={cursor}");
    }
    assert!(paged == changes);

    let address_changes = listed_changes(&router, &format!("{article_path}/address-changes")).await;
    let mut combined_address_changes = changes[..4].to_vec();
    for change in &mut combined_address_changes {
        assert_eq!(change["kind"], "address");
        change.as_object_mut().unwrap().remove("kind");
    }
    assert!(address_changes == combined_address_changes);
    let language_changes =
        listed_changes(&router, &format!("{article_path}/language-changes")).await;
    assert_eq!(language_changes.len(), 5);
    for (language_change, following) in language_changes.iter().zip([1, 2, 4, 5, 6]) {
        let cursor = language_change["id"].as_str().unwrap();
        let older = listed_changes(&router, &format!("{path}?cursor={cursor}")).await;
        assert!(older == changes[following..], "{following}");
    }

    let unchanged =
        listed_changes(&router, "/api/v1/articles/de:wien/language-address-changes").await;
    assert_eq!(transitions(&unchanged), ["en de", "und en"]);
    for (query, code) in [
        ("?cursor=1", "invalid_cursor"),
        ("?limit=0", "invalid_limit"),
        ("?limit=1&limit=2", "invalid_query"),
    ] {
        let invalid = get(&router, &format!("{path}{query}"), None).await;
        assert_eq!(invalid.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(invalid.body["error"]["code"], code, "{query}");
    }
    let missing = get(
        &router,
        "/api/v1/articles/de:missing/language-address-changes",
        None,
    )
    .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = false)]
async fn migrates_existing_articles_to_addresses_without_changing_them(pool: PgPool) {
    apply_migrations_before(&pool, ARTICLE_ADDRESSES_MIGRATION).await;
    let jane = insert_author(&pool, "jane").await;
    sqlx::query("ALTER TABLE articles DROP CONSTRAINT articles_slug_not_reserved_check")
        .execute(&pool)
        .await
        .unwrap();
    let random = insert_article_before_addresses(&pool, jane, "und", "random").await;
    sqlx::query(
        "ALTER TABLE articles
             ADD CONSTRAINT articles_slug_not_reserved_check CHECK (slug <> 'random') NOT VALID",
    )
    .execute(&pool)
    .await
    .unwrap();
    let undetermined = insert_article_before_addresses(&pool, jane, "und", "hamburg").await;
    let language_slug = insert_article_before_addresses(&pool, jane, "und", "de").await;
    let german = insert_article_before_addresses(&pool, jane, "de", "berlin").await;
    let austrian = insert_article_before_addresses(&pool, jane, "de-AT", "wien").await;
    insert_language_changes_before_addresses(&pool, german, jane).await;
    sqlx::query(
        "WITH draft AS (
             INSERT INTO document_drafts
                 (id, owner_id, kind, schema_version, document, document_bytes)
             VALUES ($1, $2, 'article', 1, '{}', 2)
             RETURNING id, kind, owner_id
         )
         INSERT INTO article_drafts (draft_id, kind, owner_id, proposed_slug, language)
         SELECT id, kind, owner_id, 'berlin', 'de' FROM draft",
    )
    .bind(Uuid::now_v7())
    .bind(jane)
    .execute(&pool)
    .await
    .unwrap();
    let before = stored_articles(&pool).await;
    assert_eq!(before.len(), 13);

    apply_all_migrations(&pool).await;

    assert_eq!(stored_articles(&pool).await, before);
    assert_eq!(counts(&pool).await, (7, 0, 2));
    for (address, article) in [
        ("random", random),
        ("hamburg", undetermined),
        ("und:hamburg", undetermined),
        ("de", language_slug),
        ("berlin", german),
        ("de:berlin", german),
        ("wien", austrian),
        ("de-at:wien", austrian),
    ] {
        assert_eq!(find(&pool, address).await.article_id, article, "{address}");
    }

    relabel(&pool, random, "und", "en", jane).await.unwrap();
    assert_eq!(current_address(&pool, random).await, "en:random");
    relabel(&pool, language_slug, "und", "de", jane)
        .await
        .unwrap();
    assert_eq!(current_address(&pool, language_slug).await, "de:de");
    create(&pool, jane, "en", "berlin").await;
    assert!(matches!(
        try_create(&pool, jane, "de", "berlin").await,
        Err(CreateArticleError::SlugTaken)
    ));
}

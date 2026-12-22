// SPDX-License-Identifier: AGPL-3.0-only

use serde::Deserialize;
use sqlx::{PgConnection, Postgres, QueryBuilder, types::Json};
use uuid::Uuid;

use super::{BotFilter, ChangeFilter, ChangeId, ChangeKind};
use crate::{
    accounts::IdentityId,
    articles::validation::{NEUTRAL_ADDRESS_REASON, NEUTRAL_SLUG_PATTERN},
};

macro_rules! revision_kind {
    () => {
        "CASE
             WHEN restored_from_revision_id IS NOT NULL THEN 'restored'
             WHEN reverted_revision_id IS NOT NULL THEN 'reverted'
             WHEN parent_revision_id IS NOT NULL THEN 'edited'
             WHEN translation_source_revision_id IS NOT NULL THEN 'translated'
             ELSE 'created'
         END"
    };
}

pub(in crate::articles) use revision_kind;

macro_rules! revision_kind_is {
    ($kind:literal) => {
        concat!(revision_kind!(), " = '", $kind, "'")
    };
}

macro_rules! address_change_kind_is {
    ($kind:literal) => {
        concat!(
            "CASE
                 WHEN language <> previous_language THEN 'language_changed'
                 ELSE 'address_changed'
             END = '",
            $kind,
            "'"
        )
    };
}

const FIRST_LANGUAGE_CHANGE_WITH_ADDRESS: &str = concat!(
    "SELECT id FROM article_address_changes WHERE ",
    address_change_kind_is!("language_changed"),
    " ORDER BY id LIMIT 1"
);

const LANGUAGE_CHANGE_WITHOUT_ADDRESS: &str = "NOT EXISTS (
         SELECT 1
         FROM article_address_changes AS recorded
         WHERE recorded.article_id = changes.article_id
             AND recorded.created_at = changes.created_at
             AND recorded.previous_language = changes.previous_language
             AND recorded.language = changes.language
     )";

const ADDRESS_CHANGES: &str = "article_address_changes";
const LANGUAGE_CHANGES: &str = "article_language_changes";

struct ChangeSource {
    table: &'static str,
    actor_column: &'static str,
    condition: &'static str,
}

impl ChangeSource {
    fn revisions(condition: &'static str) -> Self {
        Self {
            table: "article_revisions",
            actor_column: "author_identity_id",
            condition,
        }
    }

    fn history(table: &'static str, condition: &'static str) -> Self {
        Self {
            table,
            actor_column: "actor_id",
            condition,
        }
    }
}

fn sources_of(kind: ChangeKind) -> Vec<ChangeSource> {
    match kind {
        ChangeKind::Created => vec![ChangeSource::revisions(revision_kind_is!("created"))],
        ChangeKind::Edited => vec![ChangeSource::revisions(revision_kind_is!("edited"))],
        ChangeKind::Restored => vec![ChangeSource::revisions(revision_kind_is!("restored"))],
        ChangeKind::Reverted => vec![ChangeSource::revisions(revision_kind_is!("reverted"))],
        ChangeKind::Translated => vec![ChangeSource::revisions(revision_kind_is!("translated"))],
        ChangeKind::LanguageChanged => vec![
            ChangeSource::history(ADDRESS_CHANGES, address_change_kind_is!("language_changed")),
            ChangeSource::history(LANGUAGE_CHANGES, LANGUAGE_CHANGE_WITHOUT_ADDRESS),
        ],
        ChangeKind::AddressChanged => vec![ChangeSource::history(
            ADDRESS_CHANGES,
            address_change_kind_is!("address_changed"),
        )],
        ChangeKind::TextKindChanged => {
            vec![ChangeSource::history("article_text_kind_changes", "true")]
        }
        ChangeKind::TranslationLinked => vec![ChangeSource::history(
            "article_translation_changes",
            "action = 'linked'",
        )],
        ChangeKind::TranslationUnlinked => vec![ChangeSource::history(
            "article_translation_changes",
            "action = 'unlinked'",
        )],
    }
}

const PAGE_DETAILS: &str = "SELECT page.id,
        page.kind,
        to_char(page.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
            AS created_at,
        page.actor_id,
        identities.username AS actor_username,
        identities.kind AS actor_kind,
        jsonb_build_object(
            'id', articles.id,
            'language', articles.language,
            'slug', articles.slug,
            'title', articles.title,
            'title_redacted', articles.title_redacted,
            'text_kind', articles.text_kind
        ) AS article,
        CASE WHEN revisions.id IS NOT NULL THEN jsonb_build_object(
            'id', revisions.id,
            'parent_id', revisions.parent_revision_id,
            'summary', revisions.summary,
            'summary_redacted', revisions.summary_redacted,
            'redacted_at', to_char(revisions.redacted_at AT TIME ZONE 'UTC',
                                   'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
            'restored_from_revision_id', revisions.restored_from_revision_id,
            'reverted_revision_id', revisions.reverted_revision_id,
            'translation_source', CASE WHEN sources.id IS NOT NULL THEN jsonb_build_object(
                'article_id', sources.article_id,
                'revision_id', sources.id
            ) END
        ) END AS revision,
        CASE
            WHEN address_changes.id IS NOT NULL THEN jsonb_build_object(
                'previous_language', address_changes.previous_language,
                'language', address_changes.language,
                'previous_slug', CASE WHEN previous_address.redacted_at IS NULL
                    THEN address_changes.previous_slug END,
                'previous_slug_redacted', previous_address.redacted_at IS NOT NULL,
                'slug', CASE WHEN address.redacted_at IS NULL THEN address_changes.slug END,
                'slug_redacted', address.redacted_at IS NOT NULL,
                'reason', address_changes.reason,
                'reason_redacted', address_changes.reason_redacted
            )
            WHEN language_changes.id IS NOT NULL THEN jsonb_build_object(
                'previous_language', language_changes.previous_language,
                'language', language_changes.language,
                'previous_slug_redacted', false,
                'slug_redacted', false,
                'reason_redacted', false
            )
        END AS address,
        CASE WHEN text_kind_changes.id IS NOT NULL THEN jsonb_build_object(
            'previous_text_kind', text_kind_changes.previous_text_kind,
            'text_kind', text_kind_changes.text_kind
        ) END AS text_kind,
        CASE WHEN linked_articles.id IS NOT NULL THEN jsonb_build_object(
            'id', linked_articles.id,
            'language', linked_articles.language,
            'slug', linked_articles.slug,
            'title', linked_articles.title,
            'title_redacted', linked_articles.title_redacted,
            'text_kind', linked_articles.text_kind
        ) END AS linked_article
    FROM page
    JOIN articles ON articles.id = page.article_id
    LEFT JOIN identities ON identities.id = page.actor_id
    LEFT JOIN article_revisions AS revisions ON revisions.id = page.id
    LEFT JOIN article_revisions AS sources
        ON sources.id = revisions.translation_source_revision_id
    LEFT JOIN article_address_changes AS address_changes ON address_changes.id = page.id
    LEFT JOIN article_addresses AS previous_address
        ON previous_address.article_id = address_changes.article_id
       AND previous_address.language = address_changes.previous_language
       AND previous_address.slug = address_changes.previous_slug
    LEFT JOIN article_addresses AS address
        ON address.article_id = address_changes.article_id
       AND address.language = address_changes.language
       AND address.slug = address_changes.slug
    LEFT JOIN article_language_changes AS language_changes ON language_changes.id = page.id
    LEFT JOIN article_text_kind_changes AS text_kind_changes ON text_kind_changes.id = page.id
    LEFT JOIN article_translation_changes AS translation_changes
        ON translation_changes.id = page.id
    LEFT JOIN articles AS linked_articles
        ON linked_articles.id = translation_changes.linked_article_id
    ORDER BY page.id DESC";

#[derive(sqlx::FromRow)]
pub(super) struct ChangeRow {
    pub(super) id: ChangeId,
    pub(super) kind: String,
    pub(super) created_at: String,
    pub(super) actor_id: Option<IdentityId>,
    pub(super) actor_username: Option<String>,
    pub(super) actor_kind: Option<String>,
    pub(super) article: Json<ArticleReferenceRow>,
    pub(super) revision: Option<Json<ChangedRevisionRow>>,
    pub(super) address: Option<Json<AddressDetailsRow>>,
    pub(super) text_kind: Option<Json<TextKindDetailsRow>>,
    pub(super) linked_article: Option<Json<ArticleReferenceRow>>,
}

#[derive(Deserialize)]
pub(super) struct ArticleReferenceRow {
    pub(super) id: Uuid,
    pub(super) language: String,
    pub(super) slug: String,
    pub(super) title: String,
    pub(super) title_redacted: bool,
    pub(super) text_kind: String,
}

#[derive(Deserialize)]
pub(super) struct ChangedRevisionRow {
    pub(super) id: Uuid,
    pub(super) parent_id: Option<Uuid>,
    pub(super) summary: String,
    pub(super) summary_redacted: bool,
    pub(super) redacted_at: Option<String>,
    pub(super) restored_from_revision_id: Option<Uuid>,
    pub(super) reverted_revision_id: Option<Uuid>,
    pub(super) translation_source: Option<RevisionReferenceRow>,
}

#[derive(Deserialize)]
pub(super) struct RevisionReferenceRow {
    pub(super) article_id: Uuid,
    pub(super) revision_id: Uuid,
}

#[derive(Deserialize)]
pub(super) struct AddressDetailsRow {
    pub(super) previous_language: String,
    pub(super) language: String,
    pub(super) previous_slug: Option<String>,
    pub(super) previous_slug_redacted: bool,
    pub(super) slug: Option<String>,
    pub(super) slug_redacted: bool,
    pub(super) reason: Option<String>,
    pub(super) reason_redacted: bool,
}

#[derive(Deserialize)]
pub(super) struct TextKindDetailsRow {
    pub(super) previous_text_kind: String,
    pub(super) text_kind: String,
}

pub(super) async fn list_changes(
    connection: &mut PgConnection,
    account: Option<IdentityId>,
    filter: &ChangeFilter,
    before: Option<ChangeId>,
    limit: i64,
) -> Result<Vec<ChangeRow>, sqlx::Error> {
    let before = before.map_or(Uuid::max(), |change| change.as_uuid());
    let first_language_change_with_address: Option<Uuid> =
        sqlx::query_scalar(FIRST_LANGUAGE_CHANGE_WITH_ADDRESS)
            .fetch_optional(&mut *connection)
            .await?;
    let mut query = QueryBuilder::new("WITH page AS (SELECT * FROM (");
    let mut separator = "";
    for kind in filter.kinds.kinds() {
        for source in sources_of(*kind) {
            let before = match first_language_change_with_address {
                Some(first) if source.table == LANGUAGE_CHANGES => before.min(first),
                _ => before,
            };
            query.push(separator);
            push_latest_changes(&mut query, *kind, &source, account, filter, before, limit);
            separator = " UNION ALL ";
        }
    }
    query
        .push(") AS changes ORDER BY id DESC LIMIT ")
        .push_bind(limit)
        .push(") ")
        .push(PAGE_DETAILS);
    query
        .build_query_as()
        .persistent(false)
        .fetch_all(connection)
        .await
}

fn push_latest_changes(
    query: &mut QueryBuilder<Postgres>,
    kind: ChangeKind,
    source: &ChangeSource,
    account: Option<IdentityId>,
    filter: &ChangeFilter,
    before: Uuid,
    limit: i64,
) {
    let ChangeSource {
        table,
        actor_column,
        condition,
    } = *source;
    let kind = kind.as_str();
    query
        .push(format_args!(
            "(SELECT id, '{kind}' AS kind, article_id, {actor_column} AS actor_id, created_at
              FROM {table} AS changes
              WHERE {condition} AND id < "
        ))
        .push_bind(before);
    if table == ADDRESS_CHANGES {
        query
            .push(" AND NOT (reason IS NOT DISTINCT FROM ")
            .push_bind(NEUTRAL_ADDRESS_REASON)
            .push(" AND slug ~ ")
            .push_bind(NEUTRAL_SLUG_PATTERN)
            .push(")");
    }
    if let Some(account) = account {
        query
            .push(format_args!(" AND {actor_column} = "))
            .push_bind(account);
    }
    if filter.bots == BotFilter::Exclude {
        query.push(format_args!(
            " AND NOT EXISTS (SELECT 1 FROM identities AS actors
                              WHERE actors.id = changes.{actor_column} AND actors.kind = 'bot')"
        ));
    }
    if let Some(language) = &filter.language {
        query
            .push(" AND article_id IN (SELECT id FROM articles WHERE language = ANY(")
            .push_bind(language.languages())
            .push("))");
    }
    query
        .push(" ORDER BY id DESC LIMIT ")
        .push_bind(limit)
        .push(")");
}

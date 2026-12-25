// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use serde_json::Value;
use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use super::{
    DraftFilter, DraftId, DraftKind, DraftMetadata, DraftTarget, DraftTranslationSource,
    DraftVersion, PublishedDraft,
};
use crate::{
    accounts::{IdentityId, ProfileRevisionId},
    articles::{
        ArticleId, ArticleSlug, RedactionGeneration, RedactionSubject, RevisionId, TextKind,
    },
    content_language::ContentLanguage,
};

const OWNER_DRAFTS_LOCK_NAMESPACE: i32 = 0x6472_6674;

pub(super) struct NewDraft<'a> {
    pub(super) id: DraftId,
    pub(super) owner: IdentityId,
    pub(super) kind: DraftKind,
    pub(super) stored: &'a StoredDraftDocument,
    pub(super) redaction_generation: RedactionGeneration,
}

pub(super) struct StoredDraftDocument {
    pub(super) schema_version: i32,
    pub(super) encoded: String,
    pub(super) bytes: i32,
    pub(super) title: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct DraftUsageRow {
    pub(super) drafts: i64,
    pub(super) stored_bytes: i64,
}

#[derive(sqlx::FromRow)]
pub(super) struct LockedDraft {
    pub(super) version: DraftVersion,
    pub(super) redacted_version: Option<i64>,
    pub(super) document_bytes: i32,
    #[sqlx(try_from = "String")]
    pub(super) kind: DraftKind,
    pub(super) article_id: Option<ArticleId>,
    pub(super) base_revision_id: Option<Uuid>,
    pub(super) proposed_slug: Option<String>,
    pub(super) language: Option<String>,
    pub(super) text_kind: Option<String>,
    pub(super) translation_source_revision_id: Option<RevisionId>,
    pub(super) redaction_generation: RedactionGeneration,
}

impl LockedDraft {
    pub(super) fn is_redacted_after(&self, version: DraftVersion) -> bool {
        self.redacted_version
            .is_some_and(|redacted| version.get() < redacted)
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct PublicationRow {
    pub(super) article_id: ArticleId,
    pub(super) revision_id: RevisionId,
    pub(super) draft_version: DraftVersion,
    pub(super) summary: String,
}

#[derive(sqlx::FromRow)]
struct DraftMetadataRow {
    id: DraftId,
    #[sqlx(try_from = "String")]
    kind: DraftKind,
    version: DraftVersion,
    article_id: Option<ArticleId>,
    base_revision_id: Option<Uuid>,
    proposed_slug: Option<String>,
    language: String,
    text_kind: Option<String>,
    translation_source_article_id: Option<ArticleId>,
    translation_source_revision_id: Option<RevisionId>,
    title: String,
    created_at: String,
    updated_at: String,
    redacted_at: Option<String>,
}

impl From<DraftMetadataRow> for DraftMetadata {
    fn from(row: DraftMetadataRow) -> Self {
        Self {
            id: row.id,
            kind: row.kind,
            version: row.version,
            article_id: row.article_id,
            base_revision_id: row.base_revision_id,
            slug: row.proposed_slug,
            language: ContentLanguage::from_stored(&row.language),
            text_kind: row.text_kind.as_deref().map(TextKind::from_stored),
            translation_source: row
                .translation_source_article_id
                .zip(row.translation_source_revision_id)
                .map(|(article_id, revision_id)| DraftTranslationSource {
                    article_id,
                    revision_id,
                }),
            title: row.title,
            created_at: row.created_at,
            updated_at: row.updated_at,
            redacted_at: row.redacted_at,
        }
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct DraftDocumentRow {
    #[sqlx(flatten)]
    metadata: DraftMetadataRow,
    pub(super) document: Value,
    redaction_generation: RedactionGeneration,
}

impl DraftDocumentRow {
    pub(super) fn into_parts(self) -> (DraftMetadata, Value, RedactionGeneration) {
        (
            DraftMetadata::from(self.metadata),
            self.document,
            self.redaction_generation,
        )
    }
}

pub(super) async fn lock_profile_for_creation(
    connection: &mut PgConnection,
    owner: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1 FROM profiles WHERE identity_id = $1 FOR KEY SHARE")
        .bind(owner)
        .fetch_optional(connection)
        .await?;
    Ok(())
}

pub(super) async fn lock_owner_drafts(
    connection: &mut PgConnection,
    owner: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
        .bind(OWNER_DRAFTS_LOCK_NAMESPACE)
        .bind(owner_lock_key(owner))
        .execute(connection)
        .await?;
    Ok(())
}

fn owner_lock_key(owner: IdentityId) -> i32 {
    let (high, low) = owner.as_uuid().as_u64_pair();
    let folded = high ^ low;
    (folded ^ (folded >> 32)) as i32
}

pub(super) async fn find_usage(
    connection: &mut PgConnection,
    owner: IdentityId,
    excluding: Option<DraftId>,
) -> Result<DraftUsageRow, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) AS drafts, COALESCE(sum(document_bytes), 0)::int8 AS stored_bytes
         FROM document_drafts
         WHERE owner_id = $1 AND id IS DISTINCT FROM $2",
    )
    .bind(owner)
    .bind(excluding)
    .fetch_one(connection)
    .await
}

pub(super) async fn find_article_draft(
    connection: &mut PgConnection,
    owner: IdentityId,
    article: ArticleId,
) -> Result<Option<DraftId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT draft_id FROM article_drafts WHERE owner_id = $1 AND article_id = $2",
    )
    .bind(owner)
    .bind(article)
    .fetch_optional(connection)
    .await
}

pub(super) async fn find_profile_draft(
    connection: &mut PgConnection,
    owner: IdentityId,
) -> Result<Option<DraftId>, sqlx::Error> {
    sqlx::query_scalar("SELECT draft_id FROM profile_drafts WHERE owner_id = $1")
        .bind(owner)
        .fetch_optional(connection)
        .await
}

pub(super) async fn find_kind(
    executor: impl PgExecutor<'_>,
    owner: IdentityId,
    draft: DraftId,
) -> Result<Option<DraftKind>, sqlx::Error> {
    let kind: Option<String> =
        sqlx::query_scalar("SELECT kind FROM document_drafts WHERE id = $1 AND owner_id = $2")
            .bind(draft)
            .bind(owner)
            .fetch_optional(executor)
            .await?;
    kind.map(DraftKind::try_from)
        .transpose()
        .map_err(|error| sqlx::Error::Decode(Box::new(error)))
}

pub(super) async fn revision_belongs_to_article(
    connection: &mut PgConnection,
    article: ArticleId,
    revision: RevisionId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM article_revisions WHERE article_id = $1 AND id = $2)",
    )
    .bind(article)
    .bind(revision)
    .fetch_one(connection)
    .await
}

pub(super) async fn find_article_of_revision(
    connection: &mut PgConnection,
    revision: RevisionId,
) -> Result<Option<(ArticleId, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT articles.id, articles.language
         FROM article_revisions
         JOIN articles ON articles.id = article_revisions.article_id
         WHERE article_revisions.id = $1",
    )
    .bind(revision)
    .fetch_optional(connection)
    .await
}

pub(super) async fn insert_draft(
    connection: &mut PgConnection,
    draft: &NewDraft<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO document_drafts
             (id, owner_id, kind, schema_version, document, document_bytes, title,
              redaction_generation)
         VALUES ($1, $2, $3, $4, $5::jsonb, $6, $7, $8)",
    )
    .bind(draft.id)
    .bind(draft.owner)
    .bind(draft.kind.as_str())
    .bind(draft.stored.schema_version)
    .bind(&draft.stored.encoded)
    .bind(draft.stored.bytes)
    .bind(&draft.stored.title)
    .bind(draft.redaction_generation)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn insert_binding(
    connection: &mut PgConnection,
    draft: DraftId,
    owner: IdentityId,
    target: &DraftTarget,
) -> Result<(), sqlx::Error> {
    match target {
        DraftTarget::NewArticle {
            slug,
            language,
            text_kind,
        } => {
            insert_new_article_binding(
                connection,
                draft,
                owner,
                &NewArticleBinding {
                    slug: slug.as_ref(),
                    language: *language,
                    text_kind: Some(*text_kind),
                    translation_source: None,
                },
            )
            .await
        }
        DraftTarget::Translation {
            source_revision_id,
            slug,
            language,
            text_kind,
        } => {
            insert_new_article_binding(
                connection,
                draft,
                owner,
                &NewArticleBinding {
                    slug: slug.as_ref(),
                    language: *language,
                    text_kind: *text_kind,
                    translation_source: Some(*source_revision_id),
                },
            )
            .await
        }
        DraftTarget::Article {
            article_id,
            base_revision_id,
        } => insert_article_binding(connection, draft, owner, *article_id, *base_revision_id).await,
        DraftTarget::Profile {
            base_revision_id,
            language,
        } => {
            let language = language.unwrap_or(ContentLanguage::UNDETERMINED);
            insert_profile_binding(connection, draft, owner, *base_revision_id, language).await
        }
    }
}

async fn insert_profile_binding(
    connection: &mut PgConnection,
    draft: DraftId,
    owner: IdentityId,
    base: Option<ProfileRevisionId>,
    language: ContentLanguage,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO profile_drafts (draft_id, kind, owner_id, base_revision_id, language)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(draft)
    .bind(DraftKind::Profile.as_str())
    .bind(owner)
    .bind(base)
    .bind(language.as_str())
    .execute(connection)
    .await?;
    Ok(())
}

struct NewArticleBinding<'a> {
    slug: Option<&'a ArticleSlug>,
    language: ContentLanguage,
    text_kind: Option<TextKind>,
    translation_source: Option<RevisionId>,
}

async fn insert_new_article_binding(
    connection: &mut PgConnection,
    draft: DraftId,
    owner: IdentityId,
    binding: &NewArticleBinding<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO article_drafts
             (draft_id, kind, owner_id, proposed_slug, language, text_kind,
              translation_source_revision_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(draft)
    .bind(DraftKind::Article.as_str())
    .bind(owner)
    .bind(binding.slug.map(ArticleSlug::as_str))
    .bind(binding.language.as_str())
    .bind(binding.text_kind.map(TextKind::as_str))
    .bind(binding.translation_source)
    .execute(connection)
    .await?;
    Ok(())
}

async fn insert_article_binding(
    connection: &mut PgConnection,
    draft: DraftId,
    owner: IdentityId,
    article: ArticleId,
    base: RevisionId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO article_drafts (draft_id, kind, owner_id, article_id, base_revision_id)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(draft)
    .bind(DraftKind::Article.as_str())
    .bind(owner)
    .bind(article)
    .bind(base)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn lock_draft(
    connection: &mut PgConnection,
    owner: IdentityId,
    draft: DraftId,
) -> Result<Option<LockedDraft>, sqlx::Error> {
    let locked =
        sqlx::query("SELECT 1 FROM document_drafts WHERE id = $1 AND owner_id = $2 FOR UPDATE")
            .bind(draft)
            .bind(owner)
            .fetch_optional(&mut *connection)
            .await?;
    if locked.is_none() {
        return Ok(None);
    }
    sqlx::query_as(
        "SELECT document_drafts.version,
                document_drafts.redacted_version,
                document_drafts.document_bytes,
                document_drafts.kind,
                article_drafts.article_id,
                COALESCE(article_drafts.base_revision_id, profile_drafts.base_revision_id)
                    AS base_revision_id,
                article_drafts.proposed_slug,
                COALESCE(article_drafts.language, profile_drafts.language) AS language,
                article_drafts.text_kind,
                article_drafts.translation_source_revision_id,
                document_drafts.redaction_generation
         FROM document_drafts
         LEFT JOIN article_drafts ON article_drafts.draft_id = document_drafts.id
         LEFT JOIN profile_drafts ON profile_drafts.draft_id = document_drafts.id
         WHERE document_drafts.id = $1",
    )
    .bind(draft)
    .fetch_optional(connection)
    .await
}

pub(super) async fn load_document(
    connection: &mut PgConnection,
    draft: DraftId,
) -> Result<Value, sqlx::Error> {
    sqlx::query_scalar("SELECT document FROM document_drafts WHERE id = $1")
        .bind(draft)
        .fetch_one(connection)
        .await
}

pub(super) async fn update_document(
    connection: &mut PgConnection,
    draft: DraftId,
    stored: &StoredDraftDocument,
    redaction_generation: RedactionGeneration,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE document_drafts
         SET version = version + 1,
             schema_version = $2,
             document = $3::jsonb,
             document_bytes = $4,
             title = $5,
             redaction_generation = $6,
             updated_at = now()
         WHERE id = $1",
    )
    .bind(draft)
    .bind(stored.schema_version)
    .bind(&stored.encoded)
    .bind(stored.bytes)
    .bind(&stored.title)
    .bind(redaction_generation)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn update_profile_binding(
    connection: &mut PgConnection,
    draft: DraftId,
    base: Option<Uuid>,
    language: Option<ContentLanguage>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE profile_drafts
         SET base_revision_id = COALESCE($2, base_revision_id),
             language = COALESCE($3, language)
         WHERE draft_id = $1",
    )
    .bind(draft)
    .bind(base)
    .bind(language.map(ContentLanguage::as_str))
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn update_base_revision(
    connection: &mut PgConnection,
    draft: DraftId,
    base: RevisionId,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE article_drafts SET base_revision_id = $2 WHERE draft_id = $1")
        .bind(draft)
        .bind(base)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn update_proposed_slug(
    connection: &mut PgConnection,
    draft: DraftId,
    slug: &ArticleSlug,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE article_drafts SET proposed_slug = $2 WHERE draft_id = $1")
        .bind(draft)
        .bind(slug.as_str())
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn update_article_draft_language(
    connection: &mut PgConnection,
    draft: DraftId,
    language: ContentLanguage,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE article_drafts SET language = $2 WHERE draft_id = $1")
        .bind(draft)
        .bind(language.as_str())
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn update_article_draft_text_kind(
    connection: &mut PgConnection,
    draft: DraftId,
    text_kind: TextKind,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE article_drafts SET text_kind = $2 WHERE draft_id = $1")
        .bind(draft)
        .bind(text_kind.as_str())
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn delete_draft(
    connection: &mut PgConnection,
    draft: DraftId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM document_drafts WHERE id = $1")
        .bind(draft)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn find_metadata(
    executor: impl PgExecutor<'_>,
    owner: IdentityId,
    draft: DraftId,
) -> Result<Option<DraftMetadata>, sqlx::Error> {
    let row: Option<DraftMetadataRow> = sqlx::query_as(
        "SELECT document_drafts.id,
                document_drafts.kind,
                document_drafts.version,
                article_drafts.article_id,
                COALESCE(article_drafts.base_revision_id, profile_drafts.base_revision_id)
                    AS base_revision_id,
                article_drafts.proposed_slug,
                COALESCE(
                    article_drafts.language, articles.language, profile_drafts.language, 'und'
                ) AS language,
                CASE WHEN article_drafts.draft_id IS NOT NULL AND article_drafts.article_id IS NULL
                    THEN COALESCE(article_drafts.text_kind, source_articles.text_kind, 'article')
                END AS text_kind,
                translation_sources.article_id AS translation_source_article_id,
                article_drafts.translation_source_revision_id,
                document_drafts.title,
                to_char(document_drafts.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                to_char(document_drafts.updated_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at,
                to_char(document_drafts.redacted_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS redacted_at
         FROM document_drafts
         LEFT JOIN article_drafts ON article_drafts.draft_id = document_drafts.id
         LEFT JOIN articles ON articles.id = article_drafts.article_id
         LEFT JOIN article_revisions AS translation_sources
             ON translation_sources.id = article_drafts.translation_source_revision_id
         LEFT JOIN articles AS source_articles ON source_articles.id = translation_sources.article_id
         LEFT JOIN profile_drafts ON profile_drafts.draft_id = document_drafts.id
         WHERE document_drafts.id = $1 AND document_drafts.owner_id = $2",
    )
    .bind(draft)
    .bind(owner)
    .fetch_optional(executor)
    .await?;
    Ok(row.map(DraftMetadata::from))
}

pub(super) async fn find_draft_subject(
    executor: impl PgExecutor<'_>,
    owner: IdentityId,
    draft: DraftId,
) -> Result<Option<(RedactionSubject, RedactionGeneration)>, sqlx::Error> {
    let row: Option<(String, Option<Uuid>, RedactionGeneration)> = sqlx::query_as(
        "SELECT document_drafts.kind,
                CASE WHEN document_drafts.kind = 'profile' THEN document_drafts.owner_id
                     ELSE COALESCE(article_drafts.article_id, translation_sources.article_id)
                END,
                document_drafts.redaction_generation
         FROM document_drafts
         LEFT JOIN article_drafts ON article_drafts.draft_id = document_drafts.id
         LEFT JOIN article_revisions AS translation_sources
             ON translation_sources.id = article_drafts.translation_source_revision_id
         WHERE document_drafts.id = $1 AND document_drafts.owner_id = $2",
    )
    .bind(draft)
    .bind(owner)
    .fetch_optional(executor)
    .await?;
    Ok(row.and_then(|(kind, subject, generation)| {
        let subject = subject?;
        let subject = if kind == DraftKind::Profile.as_str() {
            RedactionSubject::Profile(subject)
        } else {
            RedactionSubject::Article(subject)
        };
        Some((subject, generation))
    }))
}

pub(super) async fn find_draft(
    executor: impl PgExecutor<'_>,
    owner: IdentityId,
    draft: DraftId,
) -> Result<Option<DraftDocumentRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT document_drafts.id,
                document_drafts.kind,
                document_drafts.version,
                article_drafts.article_id,
                COALESCE(article_drafts.base_revision_id, profile_drafts.base_revision_id)
                    AS base_revision_id,
                article_drafts.proposed_slug,
                COALESCE(
                    article_drafts.language, articles.language, profile_drafts.language, 'und'
                ) AS language,
                CASE WHEN article_drafts.draft_id IS NOT NULL AND article_drafts.article_id IS NULL
                    THEN COALESCE(article_drafts.text_kind, source_articles.text_kind, 'article')
                END AS text_kind,
                translation_sources.article_id AS translation_source_article_id,
                article_drafts.translation_source_revision_id,
                document_drafts.title,
                to_char(document_drafts.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                to_char(document_drafts.updated_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at,
                to_char(document_drafts.redacted_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS redacted_at,
                document_drafts.document,
                document_drafts.redaction_generation
         FROM document_drafts
         LEFT JOIN article_drafts ON article_drafts.draft_id = document_drafts.id
         LEFT JOIN articles ON articles.id = article_drafts.article_id
         LEFT JOIN article_revisions AS translation_sources
             ON translation_sources.id = article_drafts.translation_source_revision_id
         LEFT JOIN articles AS source_articles ON source_articles.id = translation_sources.article_id
         LEFT JOIN profile_drafts ON profile_drafts.draft_id = document_drafts.id
         WHERE document_drafts.id = $1 AND document_drafts.owner_id = $2",
    )
    .bind(draft)
    .bind(owner)
    .fetch_optional(executor)
    .await
}

pub(super) async fn list_drafts(
    pool: &PgPool,
    owner: IdentityId,
    filter: DraftFilter,
) -> Result<Vec<DraftMetadata>, sqlx::Error> {
    let rows: Vec<DraftMetadataRow> = sqlx::query_as(
        "SELECT document_drafts.id,
                document_drafts.kind,
                document_drafts.version,
                article_drafts.article_id,
                COALESCE(article_drafts.base_revision_id, profile_drafts.base_revision_id)
                    AS base_revision_id,
                article_drafts.proposed_slug,
                COALESCE(
                    article_drafts.language, articles.language, profile_drafts.language, 'und'
                ) AS language,
                CASE WHEN article_drafts.draft_id IS NOT NULL AND article_drafts.article_id IS NULL
                    THEN COALESCE(article_drafts.text_kind, source_articles.text_kind, 'article')
                END AS text_kind,
                translation_sources.article_id AS translation_source_article_id,
                article_drafts.translation_source_revision_id,
                document_drafts.title,
                to_char(document_drafts.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                to_char(document_drafts.updated_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at,
                to_char(document_drafts.redacted_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS redacted_at
         FROM document_drafts
         LEFT JOIN article_drafts ON article_drafts.draft_id = document_drafts.id
         LEFT JOIN articles ON articles.id = article_drafts.article_id
         LEFT JOIN article_revisions AS translation_sources
             ON translation_sources.id = article_drafts.translation_source_revision_id
         LEFT JOIN articles AS source_articles ON source_articles.id = translation_sources.article_id
         LEFT JOIN profile_drafts ON profile_drafts.draft_id = document_drafts.id
         WHERE document_drafts.owner_id = $1
           AND ($2::uuid IS NULL OR article_drafts.article_id = $2)
           AND ($3::text IS NULL OR document_drafts.kind = $3)
         ORDER BY document_drafts.updated_at DESC, document_drafts.id DESC",
    )
    .bind(owner)
    .bind(filter.article)
    .bind(filter.kind.map(DraftKind::as_str))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(DraftMetadata::from).collect())
}

pub(super) async fn find_publication(
    executor: impl PgExecutor<'_>,
    owner: IdentityId,
    draft: DraftId,
) -> Result<Option<PublicationRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT article_draft_publications.article_id,
                article_draft_publications.revision_id,
                article_draft_publications.draft_version,
                article_revisions.summary
         FROM article_draft_publications
         JOIN article_revisions
             ON article_revisions.id = article_draft_publications.revision_id
         WHERE article_draft_publications.draft_id = $1
           AND article_draft_publications.owner_id = $2",
    )
    .bind(draft)
    .bind(owner)
    .fetch_optional(executor)
    .await
}

pub(super) async fn insert_publication(
    connection: &mut PgConnection,
    draft: DraftId,
    owner: IdentityId,
    version: DraftVersion,
    article: ArticleId,
    revision: RevisionId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO article_draft_publications
             (draft_id, owner_id, draft_version, article_id, revision_id)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(draft)
    .bind(owner)
    .bind(version)
    .bind(article)
    .bind(revision)
    .execute(connection)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub(super) struct ProfilePublicationRow {
    pub(super) revision_id: ProfileRevisionId,
    pub(super) draft_version: DraftVersion,
}

pub(super) async fn find_profile_publication(
    executor: impl PgExecutor<'_>,
    owner: IdentityId,
    draft: DraftId,
) -> Result<Option<ProfilePublicationRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT revision_id, draft_version FROM profile_draft_publications
         WHERE draft_id = $1 AND owner_id = $2",
    )
    .bind(draft)
    .bind(owner)
    .fetch_optional(executor)
    .await
}

pub(super) async fn find_published_draft(
    connection: &mut PgConnection,
    owner: IdentityId,
    draft: DraftId,
) -> Result<Option<PublishedDraft>, sqlx::Error> {
    if let Some(publication) = find_publication(&mut *connection, owner, draft).await? {
        return Ok(Some(PublishedDraft::Article {
            article_id: publication.article_id,
            revision_id: publication.revision_id,
        }));
    }
    let publication = find_profile_publication(connection, owner, draft).await?;
    Ok(publication.map(|publication| PublishedDraft::Profile {
        revision_id: publication.revision_id,
    }))
}

pub(super) async fn insert_profile_publication(
    connection: &mut PgConnection,
    draft: DraftId,
    owner: IdentityId,
    version: DraftVersion,
    revision: ProfileRevisionId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO profile_draft_publications (draft_id, owner_id, draft_version, revision_id)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(draft)
    .bind(owner)
    .bind(version)
    .bind(revision)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn delete_expired_profile_publications(
    pool: &PgPool,
    retention: Duration,
    limit: i64,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM profile_draft_publications
         WHERE draft_id IN (
             SELECT draft_id FROM profile_draft_publications
             WHERE published_at < now() - make_interval(secs => $1)
             ORDER BY published_at
             LIMIT $2
             FOR UPDATE SKIP LOCKED
         )",
    )
    .bind(retention.as_secs_f64())
    .bind(limit)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub(super) async fn delete_expired_publications(
    pool: &PgPool,
    retention: Duration,
    limit: i64,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM article_draft_publications
         WHERE draft_id IN (
             SELECT draft_id FROM article_draft_publications
             WHERE published_at < now() - make_interval(secs => $1)
             ORDER BY published_at
             LIMIT $2
             FOR UPDATE SKIP LOCKED
         )",
    )
    .bind(retention.as_secs_f64())
    .bind(limit)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

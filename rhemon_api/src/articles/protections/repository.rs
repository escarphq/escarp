// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{FromRow, PgConnection, PgExecutor, PgPool, Row, postgres::PgRow};
use uuid::Uuid;

use super::models::{ListedProtection, Protection, PublicProtection};
use crate::{
    accounts::IdentityId,
    articles::{
        ArticleId, ArticleLookup,
        repository::{ArticleHeadRow, LookupKeys},
    },
    moderation::{ActorReference, ModerationNotice, utc_timestamp},
};

macro_rules! protection_is_active {
    () => {
        "(article_protections.ended_at IS NULL
          AND (article_protections.expires_at IS NULL OR article_protections.expires_at > now()))"
    };
}

macro_rules! select_protections {
    ($article_columns:literal, $join:literal, $condition:expr) => {
        concat!(
            "SELECT ",
            $article_columns,
            "article_protections.id AS protection_id,
                    article_protections.reason, article_protections.internal_note,
                    article_protections.created_by, creators.username AS created_by_username, ",
            utc_timestamp!("article_protections.created_at"),
            " AS created_at, ",
            utc_timestamp!("article_protections.expires_at"),
            " AS expires_at, ",
            utc_timestamp!(
                "COALESCE(
                     article_protections.ended_at,
                     CASE WHEN article_protections.expires_at <= now()
                         THEN article_protections.expires_at END
                 )"
            ),
            " AS ended_at,
                    article_protections.ended_by, enders.username AS ended_by_username,
                    article_protections.end_kind
             FROM article_protections ",
            $join,
            " LEFT JOIN identities AS creators ON creators.id = article_protections.created_by
             LEFT JOIN identities AS enders ON enders.id = article_protections.ended_by
             WHERE ",
            $condition
        )
    };
}

impl FromRow<'_, PgRow> for Protection {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("protection_id")?,
            reason: row.try_get("reason")?,
            internal_note: row.try_get("internal_note")?,
            created_by: ActorReference::from_columns(
                row.try_get("created_by")?,
                row.try_get("created_by_username")?,
            ),
            created_at: row.try_get("created_at")?,
            expires_at: row.try_get("expires_at")?,
            ended_at: row.try_get("ended_at")?,
            ended_by: ActorReference::from_columns(
                row.try_get("ended_by")?,
                row.try_get("ended_by_username")?,
            ),
            end_kind: row.try_get("end_kind")?,
        })
    }
}

impl FromRow<'_, PgRow> for ListedProtection {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            article: ArticleHeadRow::from_row(row)?.into(),
            protection: Protection::from_row(row)?,
        })
    }
}

pub(super) async fn lock_article(
    connection: &mut PgConnection,
    article: &ArticleLookup,
) -> Result<Option<ArticleId>, sqlx::Error> {
    let keys = LookupKeys::from(article);
    sqlx::query_scalar(
        "SELECT id
         FROM articles
         WHERE id = COALESCE(
             $1,
             (SELECT article_id FROM article_addresses
                 WHERE language = $2 AND slug = $3 AND redacted_at IS NULL)
         )
         FOR NO KEY UPDATE",
    )
    .bind(keys.id)
    .bind(keys.language)
    .bind(keys.slug)
    .fetch_optional(connection)
    .await
}

pub(super) async fn find_active_protection(
    executor: impl PgExecutor<'_>,
    article: ArticleId,
) -> Result<Option<PublicProtection>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT id, reason, ",
        utc_timestamp!("created_at"),
        " AS created_at, ",
        utc_timestamp!("expires_at"),
        " AS expires_at
         FROM article_protections
         WHERE article_id = $1 AND ",
        protection_is_active!()
    ))
    .bind(article)
    .fetch_optional(executor)
    .await
}

pub(super) async fn find_protected_translation(
    executor: impl PgExecutor<'_>,
    translation_group: Uuid,
) -> Result<Option<ArticleId>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT articles.id
         FROM articles
         JOIN article_protections ON article_protections.article_id = articles.id
         WHERE articles.translation_group_id = $1 AND ",
        protection_is_active!(),
        " LIMIT 1"
    ))
    .bind(translation_group)
    .fetch_optional(executor)
    .await
}

#[derive(Debug, Clone, Copy)]
pub(super) enum ProtectionEnd {
    Lifted,
    Replaced,
}

impl ProtectionEnd {
    fn as_str(self) -> &'static str {
        match self {
            Self::Lifted => "lifted",
            Self::Replaced => "replaced",
        }
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct EndedProtection {
    pub(super) id: Uuid,
    pub(super) expires_at: Option<String>,
}

pub(super) async fn end_active_protection(
    connection: &mut PgConnection,
    article: ArticleId,
    actor: IdentityId,
    end: ProtectionEnd,
) -> Result<Option<EndedProtection>, sqlx::Error> {
    sqlx::query_as(concat!(
        "UPDATE article_protections
         SET ended_at = clock_timestamp(), ended_by = $2, end_kind = $3
         WHERE article_id = $1 AND ",
        protection_is_active!(),
        " RETURNING id, ",
        utc_timestamp!("expires_at"),
        " AS expires_at"
    ))
    .bind(article)
    .bind(actor)
    .bind(end.as_str())
    .fetch_optional(connection)
    .await
}

pub(super) async fn close_expired_protection(
    connection: &mut PgConnection,
    article: ArticleId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_protections SET ended_at = expires_at
         WHERE article_id = $1 AND ended_at IS NULL AND expires_at <= now()",
    )
    .bind(article)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn insert_protection(
    connection: &mut PgConnection,
    id: Uuid,
    article: ArticleId,
    notice: &ModerationNotice,
    actor: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO article_protections
             (id, article_id, reason, internal_note, created_by, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6::text::timestamptz)",
    )
    .bind(id)
    .bind(article)
    .bind(&notice.reason)
    .bind(&notice.internal_note)
    .bind(actor)
    .bind(notice.expires_at())
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn read_protection(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Protection, sqlx::Error> {
    sqlx::query_as(select_protections!("", "", "article_protections.id = $1"))
        .bind(id)
        .fetch_one(connection)
        .await
}

pub(super) async fn list_article_protections(
    connection: &mut PgConnection,
    article: ArticleId,
    before: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Protection>, sqlx::Error> {
    sqlx::query_as(select_protections!(
        "",
        "",
        "article_protections.article_id = $1
             AND ($2::uuid IS NULL OR article_protections.id < $2)
         ORDER BY article_protections.id DESC
         LIMIT $3"
    ))
    .bind(article)
    .bind(before)
    .bind(limit)
    .fetch_all(connection)
    .await
}

pub(super) async fn list_protections(
    pool: &PgPool,
    active_only: bool,
    before: Option<Uuid>,
    limit: i64,
) -> Result<Vec<ListedProtection>, sqlx::Error> {
    sqlx::query_as(select_protections!(
        "articles.id, articles.head_revision_id, articles.slug, articles.language,
         articles.text_kind, articles.title, articles.title_redacted, ",
        "JOIN articles ON articles.id = article_protections.article_id",
        concat!(
            "(NOT $1 OR ",
            protection_is_active!(),
            ")
                 AND ($2::uuid IS NULL OR article_protections.id < $2)
             ORDER BY article_protections.id DESC
             LIMIT $3"
        )
    ))
    .bind(active_only)
    .bind(before)
    .bind(limit)
    .fetch_all(pool)
    .await
}

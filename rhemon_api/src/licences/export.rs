// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::LicenceReference;
use crate::{
    moderation::utc_timestamp,
    pagination::{EXPORT_PAGE_SIZE, ExportPage},
};

#[derive(Serialize)]
pub(crate) struct ExportedConsent {
    scope: ConsentScope,
    article_id: Option<Uuid>,
    revision_id: Option<Uuid>,
    licence: LicenceReference,
    confirmed_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum ConsentScope {
    Article,
    Profile,
}

#[derive(Clone, Copy)]
pub(crate) struct ArticleConsentCursor {
    article_id: Uuid,
    id: Uuid,
}

#[derive(sqlx::FromRow)]
struct ArticleConsentRow {
    id: Uuid,
    article_id: Uuid,
    revision_id: Uuid,
    licence_key: String,
    terms_version: String,
    confirmed_at: String,
}

#[derive(sqlx::FromRow)]
struct ProfileConsentRow {
    id: Uuid,
    licence_key: String,
    terms_version: String,
    confirmed_at: String,
}

pub(crate) async fn list_exported_article_consents(
    pool: &PgPool,
    account: Uuid,
    before: Option<ArticleConsentCursor>,
) -> Result<ExportPage<ExportedConsent, ArticleConsentCursor>, sqlx::Error> {
    let rows = sqlx::query_as(concat!(
        "SELECT id, article_id, revision_id, licence_key, terms_version, ",
        utc_timestamp!("created_at"),
        " AS confirmed_at
         FROM article_licence_consents
         WHERE account_id = $1 AND (article_id, id) < ($2, $3)
         ORDER BY article_id DESC, id DESC
         LIMIT $4"
    ))
    .bind(account)
    .bind(before.map_or(Uuid::max(), |cursor| cursor.article_id))
    .bind(before.map_or(Uuid::max(), |cursor| cursor.id))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    let page = ExportPage::from_rows(rows, |row: &ArticleConsentRow| ArticleConsentCursor {
        article_id: row.article_id,
        id: row.id,
    });
    Ok(page.map(ExportedConsent::from))
}

pub(crate) async fn list_exported_profile_consents(
    pool: &PgPool,
    account: Uuid,
    before: Option<Uuid>,
) -> Result<ExportPage<ExportedConsent, Uuid>, sqlx::Error> {
    let rows = sqlx::query_as(concat!(
        "SELECT id, licence_key, terms_version, ",
        utc_timestamp!("created_at"),
        " AS confirmed_at
         FROM profile_licence_consents
         WHERE account_id = $1 AND id < $2
         ORDER BY id DESC
         LIMIT $3"
    ))
    .bind(account)
    .bind(before.unwrap_or(Uuid::max()))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    let page = ExportPage::from_rows(rows, |row: &ProfileConsentRow| row.id);
    Ok(page.map(ExportedConsent::from))
}

#[derive(Serialize)]
pub(crate) struct ExportedBotConsent {
    bot_id: Uuid,
    bot_username: String,
    #[serde(flatten)]
    consent: ExportedConsent,
}

#[derive(sqlx::FromRow)]
struct BotArticleConsentRow {
    #[sqlx(flatten)]
    consent: ArticleConsentRow,
    bot_id: Uuid,
    bot_username: String,
}

#[derive(sqlx::FromRow)]
struct BotProfileConsentRow {
    #[sqlx(flatten)]
    consent: ProfileConsentRow,
    bot_id: Uuid,
    bot_username: String,
}

pub(crate) async fn list_exported_bot_article_consents(
    pool: &PgPool,
    owner: Uuid,
    before: Option<ArticleConsentCursor>,
) -> Result<ExportPage<ExportedBotConsent, ArticleConsentCursor>, sqlx::Error> {
    let rows = sqlx::query_as(concat!(
        "SELECT consents.id, consents.article_id, consents.revision_id, consents.licence_key,
                consents.terms_version, ",
        utc_timestamp!("consents.created_at"),
        " AS confirmed_at, bots.id AS bot_id, identities.username AS bot_username
         FROM article_licence_consents AS consents
         JOIN bots ON bots.id = consents.account_id
         JOIN identities ON identities.id = bots.id
         WHERE bots.owner_id = $1 AND (consents.article_id, consents.id) < ($2, $3)
         ORDER BY consents.article_id DESC, consents.id DESC
         LIMIT $4"
    ))
    .bind(owner)
    .bind(before.map_or(Uuid::max(), |cursor| cursor.article_id))
    .bind(before.map_or(Uuid::max(), |cursor| cursor.id))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    let page = ExportPage::from_rows(rows, |row: &BotArticleConsentRow| ArticleConsentCursor {
        article_id: row.consent.article_id,
        id: row.consent.id,
    });
    Ok(page.map(|row| ExportedBotConsent {
        bot_id: row.bot_id,
        bot_username: row.bot_username,
        consent: ExportedConsent::from(row.consent),
    }))
}

pub(crate) async fn list_exported_bot_profile_consents(
    pool: &PgPool,
    owner: Uuid,
    before: Option<Uuid>,
) -> Result<ExportPage<ExportedBotConsent, Uuid>, sqlx::Error> {
    let rows = sqlx::query_as(concat!(
        "SELECT consents.id, consents.licence_key, consents.terms_version, ",
        utc_timestamp!("consents.created_at"),
        " AS confirmed_at, bots.id AS bot_id, identities.username AS bot_username
         FROM profile_licence_consents AS consents
         JOIN bots ON bots.id = consents.account_id
         JOIN identities ON identities.id = bots.id
         WHERE bots.owner_id = $1 AND consents.id < $2
         ORDER BY consents.id DESC
         LIMIT $3"
    ))
    .bind(owner)
    .bind(before.unwrap_or(Uuid::max()))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    let page = ExportPage::from_rows(rows, |row: &BotProfileConsentRow| row.consent.id);
    Ok(page.map(|row| ExportedBotConsent {
        bot_id: row.bot_id,
        bot_username: row.bot_username,
        consent: ExportedConsent::from(row.consent),
    }))
}

impl From<ArticleConsentRow> for ExportedConsent {
    fn from(row: ArticleConsentRow) -> Self {
        Self {
            scope: ConsentScope::Article,
            article_id: Some(row.article_id),
            revision_id: Some(row.revision_id),
            licence: LicenceReference {
                key: row.licence_key,
                terms_version: row.terms_version,
            },
            confirmed_at: row.confirmed_at,
        }
    }
}

impl From<ProfileConsentRow> for ExportedConsent {
    fn from(row: ProfileConsentRow) -> Self {
        Self {
            scope: ConsentScope::Profile,
            article_id: None,
            revision_id: None,
            licence: LicenceReference {
                key: row.licence_key,
                terms_version: row.terms_version,
            },
            confirmed_at: row.confirmed_at,
        }
    }
}

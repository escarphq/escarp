// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::{CURRENT_LICENCE_KEY, CURRENT_TERMS_VERSION};

#[derive(sqlx::FromRow)]
pub(super) struct ConsentCounts {
    pub(super) current: i64,
    pub(super) total: i64,
}

pub(super) async fn count_article_consents(
    executor: impl PgExecutor<'_>,
    account: Uuid,
    article: Uuid,
) -> Result<ConsentCounts, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE licence_key = $3 AND terms_version = $4) AS current,
                count(*) AS total
         FROM article_licence_consents
         WHERE account_id = $1 AND article_id = $2",
    )
    .bind(account)
    .bind(article)
    .bind(CURRENT_LICENCE_KEY)
    .bind(CURRENT_TERMS_VERSION)
    .fetch_one(executor)
    .await
}

pub(super) async fn has_current_consent(
    executor: impl PgExecutor<'_>,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
                SELECT 1 FROM article_licence_consents
                WHERE account_id = $1 AND licence_key = $2 AND terms_version = $3
            ) OR EXISTS (
                SELECT 1 FROM profile_licence_consents
                WHERE account_id = $1 AND licence_key = $2 AND terms_version = $3
            )",
    )
    .bind(account)
    .bind(CURRENT_LICENCE_KEY)
    .bind(CURRENT_TERMS_VERSION)
    .fetch_one(executor)
    .await
}

pub(super) async fn insert_article_consent(
    connection: &mut PgConnection,
    account: Uuid,
    article: Uuid,
    revision: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO article_licence_consents
             (id, account_id, article_id, licence_key, terms_version, revision_id)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind(account)
    .bind(article)
    .bind(CURRENT_LICENCE_KEY)
    .bind(CURRENT_TERMS_VERSION)
    .bind(revision)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn count_profile_consents(
    executor: impl PgExecutor<'_>,
    account: Uuid,
) -> Result<ConsentCounts, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE licence_key = $2 AND terms_version = $3) AS current,
                count(*) AS total
         FROM profile_licence_consents
         WHERE account_id = $1",
    )
    .bind(account)
    .bind(CURRENT_LICENCE_KEY)
    .bind(CURRENT_TERMS_VERSION)
    .fetch_one(executor)
    .await
}

pub(super) async fn insert_profile_consent(
    connection: &mut PgConnection,
    account: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO profile_licence_consents (id, account_id, licence_key, terms_version)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind(account)
    .bind(CURRENT_LICENCE_KEY)
    .bind(CURRENT_TERMS_VERSION)
    .execute(connection)
    .await?;
    Ok(())
}

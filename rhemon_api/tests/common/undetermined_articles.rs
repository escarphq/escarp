// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_api::accounts::IdentityId;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

pub async fn insert_undetermined_article(
    pool: &PgPool,
    article_id: Uuid,
    author: IdentityId,
    slug: &str,
    title: &str,
    document: &Value,
) -> Uuid {
    let revision_id = Uuid::now_v7();
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO articles (id, slug, title, head_revision_id) VALUES ($1, $2, $3, $4)")
        .bind(article_id)
        .bind(slug)
        .bind(title)
        .bind(revision_id)
        .execute(&mut *transaction)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO article_addresses (language, slug, article_id) VALUES ('und', $1, $2)",
    )
    .bind(slug)
    .bind(article_id)
    .execute(&mut *transaction)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO article_revisions
             (id, article_id, author_identity_id, summary, schema_version, document)
         VALUES ($1, $2, $3, '', 1, $4)",
    )
    .bind(revision_id)
    .bind(article_id)
    .bind(author)
    .bind(document)
    .execute(&mut *transaction)
    .await
    .unwrap();
    transaction.commit().await.unwrap();
    revision_id
}

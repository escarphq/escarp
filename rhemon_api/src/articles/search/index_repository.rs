// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgExecutor, PgPool};

use super::engine::IndexHandle;
use crate::articles::ArticleId;

const FIRST_REPLACEMENT_DELAY: Duration = Duration::from_secs(60);
const LONGEST_REPLACEMENT_DELAY: Duration = Duration::from_secs(6 * 3600);
const RECENT_USE: Duration = Duration::from_secs(600);
const FOREIGN_INDEX_RETENTION: Duration = Duration::from_secs(24 * 3600);

#[derive(Debug, Clone, sqlx::FromRow)]
pub(super) struct SearchIndexRow {
    #[sqlx(flatten)]
    pub(super) handle: IndexHandle,
    pub(super) is_building: bool,
    pub(super) is_due: bool,
    pub(super) is_in_recent_use: bool,
    pub(super) last_article_id: Option<ArticleId>,
    pub(super) indexed_version: i64,
    pub(super) build_attempt: i64,
    pub(super) failures: i32,
}

#[derive(Debug, sqlx::FromRow)]
pub(super) struct RetiredIndexRow {
    #[sqlx(flatten)]
    pub(super) handle: IndexHandle,
    pub(super) is_abandoned: bool,
}

pub(super) async fn list_indexes(
    db: impl PgExecutor<'_>,
) -> Result<Vec<SearchIndexRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT name, structure, state = 'building' AS is_building,
                lease_expires_at <= now() AS is_due,
                lease_expires_at > now() - make_interval(secs => $1) AS is_in_recent_use,
                last_article_id, indexed_version, build_attempt, failures
         FROM article_search_indexes
         WHERE state <> 'retired'
         ORDER BY created_at DESC, name DESC",
    )
    .bind(RECENT_USE.as_secs_f64())
    .fetch_all(db)
    .await
}

pub(super) async fn list_searchable_indexes(db: &PgPool) -> Result<Vec<IndexHandle>, sqlx::Error> {
    sqlx::query_as(
        "SELECT name, structure
         FROM article_search_indexes
         WHERE state = 'active' OR (state = 'retired' AND retired_at > created_at)
         ORDER BY state = 'active' DESC, retired_at DESC",
    )
    .fetch_all(db)
    .await
}

pub(super) async fn list_known_names(db: &PgPool) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT name FROM article_search_indexes")
        .fetch_all(db)
        .await
}

pub(super) async fn start_index(
    db: &PgPool,
    newest: Option<&str>,
    name: &str,
    structure: &str,
) -> Result<bool, sqlx::Error> {
    let mut transaction = db.begin().await?;
    lock_indexes(&mut transaction).await?;
    let indexes = list_indexes(&mut *transaction).await?;
    if indexes.first().map(|index| index.handle.name.as_str()) != newest {
        return Ok(false);
    }
    sqlx::query(
        "UPDATE article_search_indexes
         SET state = 'retired', retired_at = created_at
         WHERE state = 'building'",
    )
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "INSERT INTO article_search_indexes (name, structure, created_at)
         SELECT $1, $2, greatest(clock_timestamp(), max(created_at) + interval '1 microsecond')
         FROM article_search_indexes",
    )
    .bind(name)
    .bind(structure)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(true)
}

pub(super) async fn retire_active_index(db: &PgPool, name: &str) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;
    lock_indexes(&mut transaction).await?;
    sqlx::query(
        "UPDATE article_search_indexes
         SET state = 'retired',
             retired_at = greatest(now(), created_at + interval '1 microsecond')
         WHERE name = $1 AND state = 'active'",
    )
    .bind(name)
    .execute(&mut *transaction)
    .await?;
    end_build_postponement(&mut *transaction).await?;
    transaction.commit().await
}

pub(super) async fn claim_index_build(
    db: &PgPool,
    name: &str,
    lease: Duration,
) -> Result<Option<SearchIndexRow>, sqlx::Error> {
    sqlx::query_as(
        "UPDATE article_search_indexes
         SET lease_expires_at = now() + make_interval(secs => $2),
             build_attempt = build_attempt + 1
         WHERE name = $1 AND state = 'building' AND lease_expires_at <= now()
         RETURNING name, structure, true AS is_building, false AS is_due,
                   true AS is_in_recent_use, last_article_id, indexed_version, build_attempt,
                   failures",
    )
    .bind(name)
    .bind(lease.as_secs_f64())
    .fetch_optional(db)
    .await
}

pub(super) async fn renew_index_build(
    db: &PgPool,
    build: &SearchIndexRow,
    lease: Duration,
) -> Result<bool, sqlx::Error> {
    let renewed = sqlx::query(
        "UPDATE article_search_indexes
         SET lease_expires_at = now() + make_interval(secs => $3)
         WHERE name = $1 AND state = 'building' AND build_attempt = $2",
    )
    .bind(&build.handle.name)
    .bind(build.build_attempt)
    .bind(lease.as_secs_f64())
    .execute(db)
    .await?;
    Ok(renewed.rows_affected() == 1)
}

pub(super) async fn save_index_progress(
    db: &PgPool,
    build: &SearchIndexRow,
    last_article: ArticleId,
    indexed_version: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_search_indexes
         SET last_article_id = $3,
             indexed_version = greatest(indexed_version, $4),
             lease_expires_at = now(),
             failures = 0
         WHERE name = $1 AND state = 'building' AND build_attempt = $2",
    )
    .bind(&build.handle.name)
    .bind(build.build_attempt)
    .bind(last_article)
    .bind(indexed_version)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn release_index_build(
    db: &PgPool,
    build: &SearchIndexRow,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_search_indexes
         SET lease_expires_at = now()
         WHERE name = $1 AND state = 'building' AND build_attempt = $2",
    )
    .bind(&build.handle.name)
    .bind(build.build_attempt)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn postpone_index_build(
    db: &PgPool,
    build: &SearchIndexRow,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_search_indexes
         SET failures = failures + 1,
             lease_expires_at = now() + make_interval(
                 secs => least($3 * power(2, least(failures, 20)), $4)
             )
         WHERE name = $1 AND state = 'building' AND build_attempt = $2",
    )
    .bind(&build.handle.name)
    .bind(build.build_attempt)
    .bind(FIRST_REPLACEMENT_DELAY.as_secs_f64())
    .bind(LONGEST_REPLACEMENT_DELAY.as_secs_f64())
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn end_build_postponement(db: impl PgExecutor<'_>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_search_indexes
         SET lease_expires_at = now()
         WHERE state = 'building' AND lease_expires_at > now() + make_interval(secs => $1)",
    )
    .bind(FIRST_REPLACEMENT_DELAY.as_secs_f64())
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn count_failed_build_step(
    db: &PgPool,
    build: &SearchIndexRow,
) -> Result<i32, sqlx::Error> {
    let failures: Option<i32> = sqlx::query_scalar(
        "UPDATE article_search_indexes
         SET failures = failures + 1, lease_expires_at = now()
         WHERE name = $1 AND state = 'building' AND build_attempt = $2
         RETURNING failures",
    )
    .bind(&build.handle.name)
    .bind(build.build_attempt)
    .fetch_optional(db)
    .await?;
    Ok(failures.unwrap_or_default())
}

pub(super) async fn discard_index_build(
    db: &PgPool,
    build: &SearchIndexRow,
) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;
    lock_indexes(&mut transaction).await?;
    let discarded = sqlx::query(
        "UPDATE article_search_indexes
         SET state = 'retired', retired_at = created_at
         WHERE name = $1 AND state = 'building' AND build_attempt = $2",
    )
    .bind(&build.handle.name)
    .bind(build.build_attempt)
    .execute(&mut *transaction)
    .await?;
    if discarded.rows_affected() == 1 {
        postpone_replacement(&mut *transaction).await?;
    }
    transaction.commit().await
}

pub(super) async fn postpone_replacement(db: impl PgExecutor<'_>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_search_indexes
         SET failures = failures + 1,
             lease_expires_at = now() + make_interval(
                 secs => least($1 * power(2, least(failures, 20)), $2)
             )
         WHERE state = 'active'",
    )
    .bind(FIRST_REPLACEMENT_DELAY.as_secs_f64())
    .bind(LONGEST_REPLACEMENT_DELAY.as_secs_f64())
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn activate_index(
    db: &PgPool,
    build: &SearchIndexRow,
) -> Result<bool, sqlx::Error> {
    let mut transaction = db.begin().await?;
    lock_indexes(&mut transaction).await?;
    sqlx::query(
        "UPDATE article_search_indexes
         SET state = 'retired',
             retired_at = greatest(now(), created_at + interval '1 microsecond')
         WHERE state = 'active'",
    )
    .execute(&mut *transaction)
    .await?;
    let activated = sqlx::query(
        "UPDATE article_search_indexes
         SET state = 'active', failures = 0, lease_expires_at = now()
         WHERE name = $1 AND state = 'building' AND build_attempt = $2",
    )
    .bind(&build.handle.name)
    .bind(build.build_attempt)
    .execute(&mut *transaction)
    .await?;
    if activated.rows_affected() == 0 {
        return Ok(false);
    }
    transaction.commit().await?;
    Ok(true)
}

async fn lock_indexes(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("LOCK TABLE article_search_indexes IN SHARE ROW EXCLUSIVE MODE")
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn list_deletable_indexes(
    db: &PgPool,
    grace_period: Duration,
) -> Result<Vec<RetiredIndexRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT name, structure,
                retired_at <= now() - make_interval(secs => $2) AS is_abandoned
         FROM article_search_indexes
         WHERE state = 'retired'
             AND (
                 retired_at = created_at
                 OR retired_at <= now() - make_interval(secs => $1)
             )
         ORDER BY name",
    )
    .bind(grace_period.as_secs_f64())
    .bind(FOREIGN_INDEX_RETENTION.as_secs_f64())
    .fetch_all(db)
    .await
}

pub(super) async fn forget_index(db: &PgPool, name: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM article_search_indexes WHERE name = $1 AND state = 'retired'")
        .bind(name)
        .execute(db)
        .await?;
    Ok(())
}

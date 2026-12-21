// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    models::{
        ArticleProtection, ArticleProtectionHistory, ArticleProtectionStatus, ProtectionPage,
    },
    repository::{self, ProtectionEnd},
};
use crate::{
    accounts::{IdentityId, is_restricted},
    articles::{ArticleId, ArticleLookup, ArticleReference, repository::find_article_head},
    audit::{AuditEvent, record_audit_event},
    moderation::{ModerationNotice, PageRequest, StateFilter},
    permissions::{Permission, RoleError, authorize, authorize_in_transaction, holds_permission},
};

#[derive(Debug, thiserror::Error)]
pub(super) enum ProtectionError {
    #[error("the article does not exist")]
    NotFound,
    #[error("the protection must expire in the future")]
    ExpiryNotInFuture,
    #[error(transparent)]
    Authority(#[from] RoleError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub(super) async fn protect_article(
    pool: &PgPool,
    actor: IdentityId,
    article: &ArticleLookup,
    notice: &ModerationNotice,
) -> Result<ArticleProtection, ProtectionError> {
    authorize(pool, actor, &[Permission::ArticlesProtect]).await?;
    let mut transaction = pool.begin().await?;
    let id = lock_manageable_article(&mut transaction, actor, article).await?;
    if !notice.expires_in_future(&mut transaction).await? {
        return Err(ProtectionError::ExpiryNotInFuture);
    }

    let replaced =
        repository::end_active_protection(&mut transaction, id, actor, ProtectionEnd::Replaced)
            .await?
            .map(|ended| ended.id);
    repository::close_expired_protection(&mut transaction, id).await?;
    let protection_id = Uuid::now_v7();
    repository::insert_protection(&mut transaction, protection_id, id, notice, actor).await?;
    let protection = repository::read_protection(&mut transaction, protection_id).await?;
    let article = read_article(&mut transaction, &ArticleLookup::Id(id)).await?;
    record_protection_event(
        &mut transaction,
        actor,
        "article.protected",
        id,
        json!({
            "protection_id": protection_id,
            "replaced_protection_id": replaced,
            "expires_at": protection.expires_at,
        }),
    )
    .await?;
    transaction.commit().await?;
    Ok(ArticleProtection {
        article,
        protection,
    })
}

pub(super) async fn lift_protection(
    pool: &PgPool,
    actor: IdentityId,
    article: &ArticleLookup,
) -> Result<(), ProtectionError> {
    authorize(pool, actor, &[Permission::ArticlesProtect]).await?;
    let mut transaction = pool.begin().await?;
    let id = lock_manageable_article(&mut transaction, actor, article).await?;
    let Some(lifted) =
        repository::end_active_protection(&mut transaction, id, actor, ProtectionEnd::Lifted)
            .await?
    else {
        return Ok(());
    };
    record_protection_event(
        &mut transaction,
        actor,
        "article.protection_lifted",
        id,
        json!({ "protection_id": lifted.id, "expires_at": lifted.expires_at }),
    )
    .await?;
    transaction.commit().await?;
    Ok(())
}

async fn lock_manageable_article(
    connection: &mut PgConnection,
    actor: IdentityId,
    article: &ArticleLookup,
) -> Result<ArticleId, ProtectionError> {
    authorize_in_transaction(connection, actor, &[Permission::ArticlesProtect]).await?;
    repository::lock_article(connection, article)
        .await?
        .ok_or(ProtectionError::NotFound)
}

async fn record_protection_event(
    connection: &mut PgConnection,
    actor: IdentityId,
    action: &'static str,
    article: ArticleId,
    details: Value,
) -> Result<(), sqlx::Error> {
    record_audit_event(
        connection,
        AuditEvent {
            actor: Some(actor),
            action,
            target_type: "article",
            target_id: article.as_uuid(),
            details,
        },
    )
    .await
}

async fn read_article(
    connection: &mut PgConnection,
    article: &ArticleLookup,
) -> Result<ArticleReference, ProtectionError> {
    find_article_head(connection, article)
        .await?
        .map(ArticleReference::from)
        .ok_or(ProtectionError::NotFound)
}

pub(super) async fn find_protection_status(
    pool: &PgPool,
    article: &ArticleLookup,
    viewer: Option<IdentityId>,
) -> Result<ArticleProtectionStatus, ProtectionError> {
    let mut connection = pool.acquire().await?;
    let article = read_article(&mut connection, article).await?;
    let protection = repository::find_active_protection(&mut *connection, article.id).await?;
    let can_edit = match viewer {
        Some(viewer) => Some(
            !is_restricted(&mut *connection, viewer).await?
                && (protection.is_none()
                    || holds_permission(
                        &mut *connection,
                        viewer,
                        Permission::ArticlesEditProtected,
                    )
                    .await?),
        ),
        None => None,
    };
    Ok(ArticleProtectionStatus {
        article,
        protection,
        can_edit,
    })
}

pub(super) async fn list_article_protections(
    pool: &PgPool,
    actor: IdentityId,
    article: &ArticleLookup,
    page: PageRequest,
) -> Result<ArticleProtectionHistory, ProtectionError> {
    authorize(pool, actor, &[Permission::ArticlesProtect]).await?;
    let mut connection = pool.acquire().await?;
    let article = read_article(&mut connection, article).await?;
    let mut protections = repository::list_article_protections(
        &mut connection,
        article.id,
        page.before,
        page.fetch_limit(),
    )
    .await?;
    let next_cursor = page.truncate(&mut protections, |protection| protection.id);
    Ok(ArticleProtectionHistory {
        article,
        protections,
        next_cursor,
    })
}

pub(super) async fn list_protections(
    pool: &PgPool,
    actor: IdentityId,
    state: StateFilter,
    page: PageRequest,
) -> Result<ProtectionPage, ProtectionError> {
    authorize(pool, actor, &[Permission::ArticlesProtect]).await?;
    let mut protections =
        repository::list_protections(pool, state.active_only(), page.before, page.fetch_limit())
            .await?;
    let next_cursor = page.truncate(&mut protections, |listed| listed.protection.id);
    Ok(ProtectionPage {
        protections,
        next_cursor,
    })
}

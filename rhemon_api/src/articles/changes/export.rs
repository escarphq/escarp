// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;

use super::{
    BotFilter, Change, ChangeDetails, ChangeFilter, ChangeId, ChangeKind, ChangeKindFilter,
    repository,
};
use crate::{
    accounts::IdentityId,
    articles::ArticleReference,
    pagination::{EXPORT_PAGE_SIZE, ExportPage},
};

#[derive(Serialize)]
pub(crate) struct ExportedArticleChange {
    id: ChangeId,
    kind: ChangeKind,
    created_at: String,
    article: ArticleReference,
    details: Option<ChangeDetails>,
}

impl From<Change> for ExportedArticleChange {
    fn from(change: Change) -> Self {
        Self {
            id: change.id,
            kind: change.kind,
            created_at: change.created_at,
            article: change.article,
            details: change.details,
        }
    }
}

pub(crate) async fn list_exported_article_changes(
    pool: &PgPool,
    actor: IdentityId,
    before: Option<ChangeId>,
) -> Result<ExportPage<ExportedArticleChange, ChangeId>, sqlx::Error> {
    let filter = ChangeFilter {
        kinds: ChangeKindFilter::without_revisions(),
        language: None,
        bots: BotFilter::Include,
    };
    let mut connection = pool.acquire().await?;
    let changes = repository::list_changes(
        &mut connection,
        Some(actor),
        &filter,
        before,
        EXPORT_PAGE_SIZE,
    )
    .await?
    .into_iter()
    .map(Change::try_from)
    .collect::<Result<Vec<_>, _>>()?;
    Ok(ExportPage::from_rows(changes, |change| change.id).map(ExportedArticleChange::from))
}

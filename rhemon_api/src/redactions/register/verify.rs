// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    entry::{Entry, EntryRevision, RedactionEntry},
    replay::ReplayError,
    replay_article::{find_holders, lock_addresses_of},
    store::EntryRef,
};
use crate::{
    accounts::IdentityId,
    articles::{is_comment_removal_outstanding, load_stored_mappings},
    document_reads::DocumentReads,
    redactions::{
        errors::RedactionError,
        plan::{read_revision, recorded_family},
        profile::find_outstanding_in_profile,
        repository,
        service::uuids_of,
    },
};

const UNFINISHED_KIND: &str = "replay";
const UNFINISHED_CODE: &str = "unfinished";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutstandingRemoval {
    pub entry: EntryRef,
    pub codes: BTreeSet<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutstandingRemovals(pub Vec<OutstandingRemoval>);

impl fmt::Display for OutstandingRemovals {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (position, removal) in self.0.iter().enumerate() {
            let separator = if position == 0 { "" } else { "; " };
            let codes: Vec<&str> = removal.codes.iter().copied().collect();
            write!(
                formatter,
                "{separator}{} {}: {}",
                removal.entry.kind.as_str(),
                removal.entry.id,
                codes.join(", ")
            )?;
        }
        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum OutstandingRemovalsError {
    #[error(
        "redaction_replay_incomplete: the last run of `rhemon_api reapply-redactions` did not \
         complete or left removals outstanding, run it again ({0})"
    )]
    Incomplete(String),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub async fn check_outstanding_removals(db: &PgPool) -> Result<(), OutstandingRemovalsError> {
    let rows: Vec<(String, Uuid, String)> = sqlx::query_as(
        "SELECT kind, entry_id, code FROM redaction_outstanding ORDER BY kind, entry_id, code",
    )
    .fetch_all(db)
    .await?;
    if rows.is_empty() {
        return Ok(());
    }
    let listed: Vec<String> = rows
        .iter()
        .map(|(kind, id, code)| format!("{kind} {id}: {code}"))
        .collect();
    Err(OutstandingRemovalsError::Incomplete(listed.join("; ")))
}

pub(super) async fn block_start(db: &PgPool, register: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO redaction_outstanding (entry_id, kind, code) VALUES ($1, $2, $3)
         ON CONFLICT DO NOTHING",
    )
    .bind(register)
    .bind(UNFINISHED_KIND)
    .bind(UNFINISHED_CODE)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn record_outstanding(
    db: &PgPool,
    outstanding: &[OutstandingRemoval],
) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;
    sqlx::query("DELETE FROM redaction_outstanding")
        .execute(&mut *transaction)
        .await?;
    for removal in outstanding {
        for code in &removal.codes {
            sqlx::query(
                "INSERT INTO redaction_outstanding (entry_id, kind, code) VALUES ($1, $2, $3)",
            )
            .bind(removal.entry.id)
            .bind(removal.entry.kind.as_str())
            .bind(code)
            .execute(&mut *transaction)
            .await?;
        }
    }
    transaction.commit().await
}

pub(super) async fn find_outstanding(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    entry: &Entry,
) -> Result<Option<OutstandingRemoval>, ReplayError> {
    let codes = match entry {
        Entry::MediaRemoval(removal) => find_present_media(connection, &[removal.id]).await?,
        Entry::CommentRemoval(removal) => {
            let is_outstanding = is_comment_removal_outstanding(connection, &removal.event).await?;
            is_outstanding.then_some("comment").into_iter().collect()
        }
        Entry::Redaction(redaction) => {
            let mut codes =
                find_present_media(connection, &uuids_of(&redaction.affected, "media")).await?;
            codes.extend(match redaction.subject.kind.as_str() {
                "article" => find_outstanding_in_article(connection, reads, redaction).await?,
                "profile" => {
                    find_outstanding_in_profile(
                        connection,
                        reads,
                        redaction.id,
                        IdentityId::from_uuid(redaction.subject.id),
                        &redaction.targets,
                        &redaction.affected,
                        &redaction.retired_ids(),
                    )
                    .await?
                }
                _ => {
                    return Err(ReplayError::UnsupportedSubject {
                        entry: redaction.id,
                        subject_type: redaction.subject.kind.clone(),
                    });
                }
            });
            codes
        }
    };
    Ok((!codes.is_empty()).then(|| OutstandingRemoval {
        entry: entry.reference(),
        codes,
    }))
}

async fn find_present_media(
    connection: &mut PgConnection,
    media: &[Uuid],
) -> Result<BTreeSet<&'static str>, sqlx::Error> {
    let is_present: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM media WHERE id = ANY($1) AND status <> 'removed')",
    )
    .bind(media)
    .fetch_one(connection)
    .await?;
    Ok(is_present.then_some("media").into_iter().collect())
}

async fn find_outstanding_in_article(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    entry: &RedactionEntry,
) -> Result<BTreeSet<&'static str>, ReplayError> {
    let mut codes = BTreeSet::new();
    let article_id = entry.subject.id;
    let Some(article) = repository::find_article(connection, article_id).await? else {
        return Ok(codes);
    };
    if holds_removed_content(connection, reads, entry).await? {
        codes.insert("element");
    }
    let summaries: Vec<Uuid> = entry.cleared_summaries().into_iter().collect();
    let holds_summary: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM article_revisions
             WHERE article_id = $1 AND id = ANY($2) AND NOT (summary_redacted AND summary = ''))",
    )
    .bind(article_id)
    .bind(&summaries)
    .fetch_one(&mut *connection)
    .await?;
    if holds_summary {
        codes.insert("summary");
    }
    if holds_outdated_title(connection, reads, entry, article.head_revision_id).await? {
        codes.insert("title");
    }

    let recorded = lock_addresses_of(connection, entry).await?;
    if recorded.found.iter().any(|address| {
        !address.redacted || (address.language == article.language && address.slug == article.slug)
    }) {
        codes.insert("address");
    }
    let addresses: Vec<Uuid> = recorded.found.iter().map(|address| address.id).collect();
    let reasons = repository::find_reason_rows(
        connection,
        article_id,
        &addresses,
        &uuids_of(&entry.affected, "address_change_reasons"),
        false,
    )
    .await?;
    if !reasons.is_empty() {
        codes.insert("address_change_reason");
    }
    Ok(codes)
}

async fn holds_removed_content(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    entry: &RedactionEntry,
) -> Result<bool, ReplayError> {
    let article_id = entry.subject.id;
    let recorded = entry.retired_ids();
    let mappings = load_stored_mappings(connection, "article", article_id).await?;
    let family = recorded_family(&recorded, &entry.affected, &mappings);
    let everything = entry.targets_everything();
    let listed: BTreeMap<Uuid, &EntryRevision> = entry
        .revisions
        .iter()
        .map(|revision| (revision.revision_id, revision))
        .collect();
    let holders = find_holders(connection, article_id, &recorded).await?;
    let family_holders = find_holders(connection, article_id, &family).await?;
    for info in repository::list_revisions(connection, article_id).await? {
        let (is_affected, forbidden) = match listed.get(&info.id) {
            None => (holders.contains(&info.id), &recorded),
            Some(revision) => (
                revision.removes_content() && (everything || family_holders.contains(&info.id)),
                &family,
            ),
        };
        if !is_affected {
            continue;
        }
        let holds_content = match read_revision(connection, reads, &info).await {
            Ok((document, _permit)) if everything && listed.contains_key(&info.id) => {
                !document.is_fully_removed()
            }
            Ok((document, _permit)) => {
                let removed = document.removed_ids();
                document
                    .positional_ids()
                    .intersection(forbidden)
                    .any(|id| !removed.contains(id))
            }
            Err(RedactionError::UnsupportedDocument) => true,
            Err(error) => return Err(ReplayError::from(error)),
        };
        if holds_content {
            return Ok(true);
        }
    }
    Ok(false)
}

async fn holds_outdated_title(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    entry: &RedactionEntry,
    head: Uuid,
) -> Result<bool, ReplayError> {
    if entry.retired.is_empty() {
        return Ok(false);
    }
    let infos = repository::list_revisions(connection, entry.subject.id).await?;
    let Some(info) = infos.iter().find(|info| info.id == head) else {
        return Ok(false);
    };
    let is_title_removed = match read_revision(connection, reads, info).await {
        Ok((document, _permit)) => document.title_text().is_empty(),
        Err(RedactionError::UnsupportedDocument) => false,
        Err(error) => return Err(ReplayError::from(error)),
    };
    if !is_title_removed {
        return Ok(false);
    }
    let holds_title: bool = sqlx::query_scalar("SELECT title <> '' FROM articles WHERE id = $1")
        .bind(entry.subject.id)
        .fetch_one(connection)
        .await?;
    Ok(holds_title)
}

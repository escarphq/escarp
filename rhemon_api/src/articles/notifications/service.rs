// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashMap;

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::repository::{self, EventRange, NotificationRow};
use crate::{
    accounts::{IdentityId, IdentityKind},
    articles::{
        ArticleId, ArticleReference, PageSize, RevisionId, TextKind,
        discussions::{Comment, CommentId, find_comments},
        service::{fetch_limit, truncate_to_page},
    },
    content_language::ContentLanguage,
    pagination::TimestampCursor,
};

const MAX_UNREAD_COUNT: i64 = 99;

#[derive(Serialize)]
struct Actor {
    id: IdentityId,
    username: String,
    kind: IdentityKind,
}

#[derive(Serialize)]
struct NotifiedRevision {
    id: RevisionId,
    summary: String,
    summary_redacted: bool,
}

#[derive(Serialize)]
struct Notification {
    id: Uuid,
    kind: String,
    created_at: String,
    read: bool,
    article: ArticleReference,
    actor: Actor,
    revision: Option<NotifiedRevision>,
    comment: Option<Comment>,
}

#[derive(Serialize)]
pub(super) struct NotificationPage {
    notifications: Vec<Notification>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
pub(super) struct UnreadCount {
    unread: i64,
    capped: bool,
}

impl NotificationRow {
    fn cursor(&self) -> TimestampCursor {
        TimestampCursor {
            micros: self.created_at_micros,
            id: self.id,
        }
    }

    fn into_notification(
        self,
        read_until: Option<TimestampCursor>,
        comments: &mut HashMap<CommentId, Comment>,
    ) -> Notification {
        let is_read = read_until.is_some_and(|read_until| {
            (self.created_at_micros, self.id) <= (read_until.micros, read_until.id)
        });
        Notification {
            id: self.id,
            kind: self.kind,
            created_at: self.created_at,
            read: is_read,
            article: ArticleReference {
                id: ArticleId::from(self.article_id),
                language: ContentLanguage::from_stored(&self.language),
                slug: self.slug,
                title: self.title,
                title_redacted: self.title_redacted,
                text_kind: TextKind::from_stored(&self.text_kind),
            },
            actor: Actor {
                id: self.actor_id,
                username: self.actor_username,
                kind: self.actor_kind,
            },
            revision: self
                .summary
                .zip(self.summary_redacted)
                .map(|(summary, summary_redacted)| NotifiedRevision {
                    id: RevisionId::from(self.id),
                    summary,
                    summary_redacted,
                }),
            comment: comments.remove(&CommentId::from(self.id)),
        }
    }
}

pub(super) async fn list_notifications(
    db: &PgPool,
    account: IdentityId,
    before: Option<TimestampCursor>,
    unread_only: bool,
    page_size: PageSize,
) -> Result<NotificationPage, sqlx::Error> {
    let mut snapshot = repository::begin_event_scan(db).await?;
    let read_until = repository::find_read_marker(&mut *snapshot, account).await?;
    let range = EventRange {
        account,
        before,
        after: read_until.filter(|_| unread_only),
        limit: fetch_limit(page_size),
    };
    let mut rows = repository::list_notifications(&mut snapshot, &range).await?;
    let next_cursor = truncate_to_page(&mut rows, page_size).map(|row| row.cursor().to_string());
    let commented: Vec<CommentId> = rows
        .iter()
        .filter(|row| row.summary.is_none())
        .map(|row| CommentId::from(row.id))
        .collect();
    let mut comments = find_comments(&mut *snapshot, &commented).await?;
    snapshot.commit().await?;

    Ok(NotificationPage {
        notifications: rows
            .into_iter()
            .map(|row| row.into_notification(read_until, &mut comments))
            .collect(),
        next_cursor,
    })
}

pub(super) async fn count_unread_notifications(
    db: &PgPool,
    account: IdentityId,
) -> Result<UnreadCount, sqlx::Error> {
    let mut snapshot = repository::begin_event_scan(db).await?;
    let range = EventRange {
        account,
        before: None,
        after: repository::find_read_marker(&mut *snapshot, account).await?,
        limit: MAX_UNREAD_COUNT + 1,
    };
    let unread = repository::count_notifications(&mut snapshot, &range).await?;
    snapshot.commit().await?;
    Ok(UnreadCount {
        unread: unread.min(MAX_UNREAD_COUNT),
        capped: unread > MAX_UNREAD_COUNT,
    })
}

pub(super) async fn mark_notifications_read(
    db: &PgPool,
    account: IdentityId,
    until: Uuid,
) -> Result<bool, sqlx::Error> {
    repository::advance_read_marker(db, account, until).await
}

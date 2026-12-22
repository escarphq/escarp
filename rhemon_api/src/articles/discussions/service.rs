// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashMap;

use serde_json::{Value, json};
use sqlx::{PgConnection, PgExecutor, PgPool, Postgres, Transaction, types::Json};
use uuid::Uuid;

use super::{
    body::CommentBody,
    limits::{CommentLimitExceeded, check_comment_usage},
    models::{
        Comment, CommentCursor, CommentDeletion, CommentId, CommentListFilter, CommentThread,
        Discussion, ListedComment, ListedCommentPage, ModeratedComment, ReplyPage, ThreadPageSize,
    },
    removals::{CommentRemovalState, record_removal_event},
    repository::{self, CommentRow, ListedCommentRow, LockedCommentRow, NewComment, ThreadRow},
};
use crate::{
    accounts::{AccountRestricted, ContributionError, IdentityId, require_unrestricted},
    articles::{
        ArticleId, ArticleLookup, ArticleReference, FindArticleError, PageSize, TextKind,
        previews::shorten_excerpt, repository::find_article_head, service::fetch_limit,
    },
    audit::{AuditEvent, record_audit_event},
    content_language::ContentLanguage,
    moderation::ActorReference,
    permissions::{Permission, RoleError, authorize, authorize_in_transaction},
};

const PREVIEWED_REPLIES: u8 = 3;
const READ_SNAPSHOT: &str = "BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY";
const MODERATION_PERMISSION: [Permission; 1] = [Permission::DiscussionsModerate];

#[derive(Debug, thiserror::Error)]
pub(super) enum CreateCommentError {
    #[error("the article does not exist")]
    ArticleNotFound,
    #[error("replies are only possible to top-level comments of the same article")]
    InvalidParent,
    #[error("the comment to reply to was deleted")]
    ParentDeleted,
    #[error("the identifier already belongs to another comment")]
    IdTaken,
    #[error(transparent)]
    LimitExceeded(#[from] CommentLimitExceeded),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub(super) enum EditCommentError {
    #[error("the comment does not exist")]
    NotFound,
    #[error("the comment was deleted")]
    Deleted,
    #[error("the comment has changed since the given version")]
    StaleVersion { current: i64 },
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub(super) enum ModerateCommentError {
    #[error("the comment does not exist")]
    NotFound,
    #[error("the text of the comment was erased and cannot be restored")]
    Erased,
    #[error(transparent)]
    Role(#[from] RoleError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub(super) enum EraseCommentError {
    #[error("the comment does not exist")]
    NotFound,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<ContributionError> for CreateCommentError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::Restricted(restricted) => restricted.into(),
            ContributionError::Database(error) => Self::Database(error),
        }
    }
}

impl From<ContributionError> for EditCommentError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::Restricted(restricted) => restricted.into(),
            ContributionError::Database(error) => Self::Database(error),
        }
    }
}

pub(super) struct ModerationOutcome {
    pub(super) comment: Comment,
    pub(super) removal_event: Option<Uuid>,
}

pub(super) enum CreatedComment {
    New(Comment),
    Repeated(Comment),
}

pub(super) async fn find_discussion(
    db: &PgPool,
    article: &ArticleLookup,
    after: Option<CommentCursor>,
    page_size: ThreadPageSize,
) -> Result<Discussion, FindArticleError> {
    let mut snapshot = db.begin_with(READ_SNAPSHOT).await?;
    let article = find_article_head(&mut snapshot, article)
        .await?
        .ok_or(FindArticleError::NotFound)?;
    let fetched = i64::from(page_size.get()) + 1;
    let mut rows = repository::list_threads(&mut snapshot, article.id, after, fetched).await?;
    let next_cursor = truncate_to_page(&mut rows, page_size.get(), |row| row.comment.cursor());
    let mut replies = list_first_replies(&mut snapshot, &rows).await?;
    snapshot.commit().await?;

    let threads = rows
        .into_iter()
        .map(|row| {
            let comment = Comment::from(row.comment);
            let mut replies = replies.remove(&comment.id).unwrap_or_default();
            let replies_next_cursor =
                truncate_to_page(&mut replies, PREVIEWED_REPLIES, CommentRow::cursor);
            CommentThread {
                comment,
                reply_count: row.reply_count,
                replies: replies.into_iter().map(Comment::from).collect(),
                replies_next_cursor,
            }
        })
        .collect();
    Ok(Discussion {
        article: ArticleReference::from(article),
        threads,
        next_cursor,
    })
}

async fn list_first_replies(
    connection: &mut PgConnection,
    threads: &[ThreadRow],
) -> Result<HashMap<CommentId, Vec<CommentRow>>, sqlx::Error> {
    let parents: Vec<Uuid> = threads
        .iter()
        .filter(|thread| thread.reply_count > 0)
        .map(|thread| thread.comment.cursor().id.as_uuid())
        .collect();
    let limit = i64::from(PREVIEWED_REPLIES) + 1;
    let mut replies: HashMap<CommentId, Vec<CommentRow>> = HashMap::new();
    for reply in repository::list_first_replies(connection, &parents, limit).await? {
        if let Some(parent) = reply.parent_id {
            replies.entry(parent).or_default().push(reply);
        }
    }
    Ok(replies)
}

pub(super) async fn find_replies(
    db: &PgPool,
    parent: CommentId,
    after: Option<CommentCursor>,
    page_size: PageSize,
) -> Result<Option<ReplyPage>, sqlx::Error> {
    let mut snapshot = db.begin_with(READ_SNAPSHOT).await?;
    if find_comment(&mut *snapshot, parent).await?.is_none() {
        return Ok(None);
    }
    let mut rows =
        repository::list_replies(&mut snapshot, parent, after, fetch_limit(page_size)).await?;
    snapshot.commit().await?;

    let next_cursor = truncate_to_page(&mut rows, page_size.get(), CommentRow::cursor);
    Ok(Some(ReplyPage {
        comments: rows.into_iter().map(Comment::from).collect(),
        next_cursor,
    }))
}

fn truncate_to_page<T>(
    rows: &mut Vec<T>,
    page_size: u8,
    cursor: impl Fn(&T) -> CommentCursor,
) -> Option<CommentCursor> {
    let page_size = usize::from(page_size);
    if rows.len() <= page_size {
        return None;
    }
    rows.truncate(page_size);
    rows.last().map(cursor)
}

pub(super) async fn find_comment(
    executor: impl PgExecutor<'_>,
    id: CommentId,
) -> Result<Option<Comment>, sqlx::Error> {
    let row = repository::find_comment(executor, id).await?;
    Ok(row.map(Comment::from))
}

pub(in crate::articles) async fn find_comments(
    executor: impl PgExecutor<'_>,
    ids: &[CommentId],
) -> Result<HashMap<CommentId, Comment>, sqlx::Error> {
    let rows = repository::find_comments(executor, ids).await?;
    Ok(rows
        .into_iter()
        .map(Comment::from)
        .map(|comment| (comment.id, comment))
        .collect())
}

async fn load_comment(
    connection: &mut PgConnection,
    id: CommentId,
) -> Result<Comment, sqlx::Error> {
    find_comment(connection, id)
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

async fn begin_author_write(
    db: &PgPool,
    author: IdentityId,
) -> Result<Transaction<'static, Postgres>, ContributionError> {
    let mut transaction = db.begin().await?;
    repository::lock_author_comments(&mut transaction, author).await?;
    require_unrestricted(&mut transaction, author).await?;
    Ok(transaction)
}

pub(super) async fn create_comment(
    db: &PgPool,
    article: &ArticleLookup,
    author: IdentityId,
    id: CommentId,
    parent: Option<CommentId>,
    body: &CommentBody,
) -> Result<CreatedComment, CreateCommentError> {
    let mut transaction = begin_author_write(db, author).await?;
    let article = find_article_head(&mut transaction, article)
        .await?
        .ok_or(CreateCommentError::ArticleNotFound)?
        .id;
    let new_comment = NewComment {
        id,
        article,
        parent,
        author,
        body,
    };
    match repository::matches_existing_comment(&mut transaction, &new_comment).await? {
        Some(true) => {
            let comment = load_comment(&mut transaction, id).await?;
            return Ok(CreatedComment::Repeated(comment));
        }
        Some(false) => return Err(CreateCommentError::IdTaken),
        None => {}
    }
    if let Some(parent) = parent {
        check_parent(&mut transaction, article, parent).await?;
    }
    check_comment_usage(&repository::find_comment_usage(&mut transaction, author).await?)?;
    if !repository::insert_comment(&mut transaction, &new_comment).await? {
        return Err(CreateCommentError::IdTaken);
    }
    let comment = load_comment(&mut transaction, id).await?;
    transaction.commit().await?;
    Ok(CreatedComment::New(comment))
}

async fn check_parent(
    connection: &mut PgConnection,
    article: ArticleId,
    parent: CommentId,
) -> Result<(), CreateCommentError> {
    let parent = repository::lock_parent(connection, parent)
        .await?
        .filter(|parent| parent.article_id == article && !parent.is_reply)
        .ok_or(CreateCommentError::InvalidParent)?;
    if parent.is_deleted {
        return Err(CreateCommentError::ParentDeleted);
    }
    Ok(())
}

pub(super) async fn edit_own_comment(
    db: &PgPool,
    author: IdentityId,
    id: CommentId,
    version: i64,
    body: &CommentBody,
) -> Result<Comment, EditCommentError> {
    let mut transaction = begin_author_write(db, author).await?;
    let current = repository::lock_comment(&mut transaction, id)
        .await?
        .filter(|comment| comment.author_identity_id == author)
        .ok_or(EditCommentError::NotFound)?;
    if current.deletion.is_some() {
        return Err(EditCommentError::Deleted);
    }
    if current.version != version {
        return Err(EditCommentError::StaleVersion {
            current: current.version,
        });
    }
    repository::update_changed_body(&mut transaction, id, body).await?;
    let comment = load_comment(&mut transaction, id).await?;
    transaction.commit().await?;
    Ok(comment)
}

pub(super) async fn erase_own_comment(
    db: &PgPool,
    author: IdentityId,
    id: CommentId,
) -> Result<Option<Uuid>, EraseCommentError> {
    let mut transaction = db.begin().await?;
    let current = repository::lock_comment(&mut transaction, id)
        .await?
        .filter(|comment| comment.author_identity_id == author)
        .ok_or(EraseCommentError::NotFound)?;
    if !current.has_body {
        return Ok(None);
    }
    let deletion = current.deletion.unwrap_or(CommentDeletion::Author);
    let event = delete_comment(&mut transaction, id, deletion, true).await?;
    transaction.commit().await?;
    Ok(Some(event))
}

async fn delete_comment(
    connection: &mut PgConnection,
    id: CommentId,
    deletion: CommentDeletion,
    erase: bool,
) -> Result<Uuid, sqlx::Error> {
    repository::mark_deleted(connection, id, deletion, erase, None).await?;
    let state = if erase {
        CommentRemovalState::Erased
    } else {
        CommentRemovalState::Hidden
    };
    record_removal_event(connection, id, state, Some(deletion)).await
}

pub(super) async fn find_comment_for_moderation(
    db: &PgPool,
    moderator: IdentityId,
    id: CommentId,
) -> Result<ModeratedComment, ModerateCommentError> {
    authorize(db, moderator, &MODERATION_PERMISSION).await?;
    repository::find_comment_for_moderation(db, id)
        .await?
        .map(ModeratedComment::from)
        .ok_or(ModerateCommentError::NotFound)
}

pub(super) async fn list_comments_for_moderation(
    db: &PgPool,
    moderator: IdentityId,
    article: Option<&ArticleLookup>,
    filter: &CommentListFilter,
    before: Option<CommentCursor>,
    page_size: PageSize,
) -> Result<ListedCommentPage, ModerateCommentError> {
    authorize(db, moderator, &MODERATION_PERMISSION).await?;
    let mut snapshot = db.begin_with(READ_SNAPSHOT).await?;
    let article = match article {
        Some(lookup) => Some(
            find_article_head(&mut snapshot, lookup)
                .await?
                .ok_or(ModerateCommentError::NotFound)?
                .id,
        ),
        None => None,
    };
    let fetched = i64::from(page_size.get()) + 1;
    let mut rows =
        repository::list_comments_for_moderation(&mut snapshot, article, filter, before, fetched)
            .await?;
    snapshot.commit().await?;
    let next_cursor = truncate_to_page(&mut rows, page_size.get(), ListedCommentRow::cursor);
    Ok(ListedCommentPage {
        comments: rows.into_iter().map(ListedComment::from).collect(),
        next_cursor,
    })
}

impl From<ListedCommentRow> for ListedComment {
    fn from(row: ListedCommentRow) -> Self {
        let excerpt = row.visible_body.map(|Json(body)| {
            let text = body.plain_text();
            shorten_excerpt(&text.split_whitespace().collect::<Vec<_>>().join(" "))
        });
        Self {
            id: row.id,
            article: ArticleReference {
                id: ArticleId::from(row.article_id),
                language: ContentLanguage::from_stored(&row.article_language),
                slug: row.article_slug,
                title: row.article_title,
                title_redacted: row.article_title_redacted,
                text_kind: TextKind::from_stored(&row.article_text_kind),
            },
            parent_id: row.parent_id,
            author: ActorReference {
                id: row.author_id,
                username: row.author_username,
            },
            created_at: row.created_at,
            edited_at: row.edited_at,
            state: row.state,
            deleted: row.deletion,
            deleted_at: row.deleted_at,
            excerpt_truncated: excerpt.as_ref().is_some_and(|excerpt| excerpt.truncated),
            excerpt: excerpt.map(|excerpt| excerpt.text),
        }
    }
}

pub(super) async fn remove_comment(
    db: &PgPool,
    moderator: IdentityId,
    id: CommentId,
    erase: bool,
) -> Result<ModerationOutcome, ModerateCommentError> {
    let (mut transaction, current) = begin_moderation(db, moderator, id).await?;
    let mut removal_event = None;
    if current.deletion.is_none() || (erase && current.has_body) {
        let deletion = CommentDeletion::Moderator;
        removal_event = Some(delete_comment(&mut transaction, id, deletion, erase).await?);
        let details = json!({
            "article_id": current.article_id,
            "author_id": current.author_identity_id,
            "erased": erase,
        });
        record_moderation(&mut transaction, moderator, "comment.removed", id, details).await?;
    }
    let comment = load_comment(&mut transaction, id).await?;
    transaction.commit().await?;
    Ok(ModerationOutcome {
        comment,
        removal_event,
    })
}

pub(super) async fn restore_comment(
    db: &PgPool,
    moderator: IdentityId,
    id: CommentId,
) -> Result<ModerationOutcome, ModerateCommentError> {
    let (mut transaction, current) = begin_moderation(db, moderator, id).await?;
    if !current.has_body {
        return Err(ModerateCommentError::Erased);
    }
    let mut removal_event = None;
    if current.deletion == Some(CommentDeletion::Moderator) {
        repository::mark_restored(&mut transaction, id).await?;
        let state = CommentRemovalState::Visible;
        removal_event = Some(record_removal_event(&mut transaction, id, state, None).await?);
        let details = json!({
            "article_id": current.article_id,
            "author_id": current.author_identity_id,
        });
        record_moderation(&mut transaction, moderator, "comment.restored", id, details).await?;
    }
    let comment = load_comment(&mut transaction, id).await?;
    transaction.commit().await?;
    Ok(ModerationOutcome {
        comment,
        removal_event,
    })
}

async fn begin_moderation(
    db: &PgPool,
    moderator: IdentityId,
    id: CommentId,
) -> Result<(Transaction<'static, Postgres>, LockedCommentRow), ModerateCommentError> {
    authorize(db, moderator, &MODERATION_PERMISSION).await?;
    let mut transaction = db.begin().await?;
    authorize_in_transaction(&mut transaction, moderator, &MODERATION_PERMISSION).await?;
    let comment = repository::lock_comment(&mut transaction, id)
        .await?
        .ok_or(ModerateCommentError::NotFound)?;
    Ok((transaction, comment))
}

async fn record_moderation(
    connection: &mut PgConnection,
    moderator: IdentityId,
    action: &'static str,
    id: CommentId,
    details: Value,
) -> Result<(), sqlx::Error> {
    record_audit_event(
        connection,
        AuditEvent {
            actor: Some(moderator),
            action,
            target_type: "comment",
            target_id: id.as_uuid(),
            details,
        },
    )
    .await
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CommentText {
    pub(crate) article_id: ArticleId,
    pub(crate) author_id: IdentityId,
    pub(crate) text: Option<String>,
    pub(crate) is_deleted: bool,
}

pub(crate) async fn find_comment_text(
    executor: impl PgExecutor<'_>,
    id: Uuid,
) -> Result<Option<CommentText>, sqlx::Error> {
    let stored = repository::find_stored_body(executor, CommentId::from(id)).await?;
    Ok(stored.map(|stored| CommentText {
        article_id: stored.article_id,
        author_id: stored.author_identity_id,
        text: stored.body.map(|Json(body)| body.plain_text()),
        is_deleted: stored.is_deleted,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STORED_COMMENT: &str = "WITH author AS (
             INSERT INTO identities (id, kind, username)
             VALUES ($1, 'bot', 'archivist')
         ),
         article AS (
             INSERT INTO articles (id, slug, title, head_revision_id)
             VALUES ($2, 'maps', 'Maps', $3)
         ),
         address AS (
             INSERT INTO article_addresses (language, slug, article_id)
             VALUES ('und', 'maps', $2)
         ),
         revision AS (
             INSERT INTO article_revisions
                 (id, article_id, author_identity_id, summary, schema_version, document)
             VALUES ($3, $2, $1, '', 1, '{}')
         )
         INSERT INTO article_comments
             (id, article_id, author_identity_id, body, deletion, deleted_at)
         VALUES ($4, $2, $1, $5, 'moderator', now())";

    #[sqlx::test(migrations = "../migrations")]
    async fn reads_the_text_of_removed_comments_until_it_is_erased(pool: PgPool) {
        let author = Uuid::now_v7();
        let article = Uuid::now_v7();
        let id = CommentId::from(Uuid::now_v7());
        let body = json!([
            { "type": "paragraph", "content": [{ "type": "text", "text": "Reported" }] }
        ]);
        sqlx::query(STORED_COMMENT)
            .bind(author)
            .bind(article)
            .bind(Uuid::now_v7())
            .bind(id)
            .bind(body)
            .execute(&pool)
            .await
            .unwrap();

        let stored = |text: Option<&str>| CommentText {
            article_id: ArticleId::from(article),
            author_id: IdentityId::from_uuid(author),
            text: text.map(str::to_owned),
            is_deleted: true,
        };
        assert_eq!(
            find_comment_text(&pool, id.as_uuid()).await.unwrap(),
            Some(stored(Some("Reported")))
        );

        let erased = erase_own_comment(&pool, IdentityId::from_uuid(author), id).await;
        assert!(erased.unwrap().is_some());
        assert_eq!(
            find_comment_text(&pool, id.as_uuid()).await.unwrap(),
            Some(stored(None))
        );
        assert_eq!(
            find_comment_text(&pool, Uuid::now_v7()).await.unwrap(),
            None
        );
    }
}

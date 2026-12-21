// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    models::{CommentDeletion, CommentId},
    repository,
};
use crate::{
    accounts::IdentityId,
    audit::{AuditEvent, record_audit_event},
    redactions::enqueue_comment_removal_entry,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum CommentRemovalState {
    Hidden,
    Erased,
    Visible,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub(crate) struct CommentRemovalEvent {
    pub(crate) id: Uuid,
    pub(crate) comment_id: CommentId,
    pub(crate) sequence: i64,
    pub(crate) state: CommentRemovalState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) deletion: Option<CommentDeletion>,
    pub(crate) occurred_at: String,
}

impl CommentRemovalEvent {
    pub(crate) fn is_consistent(&self) -> bool {
        let is_deletion_expected = match self.state {
            CommentRemovalState::Hidden => self.deletion == Some(CommentDeletion::Moderator),
            CommentRemovalState::Erased => self.deletion.is_some(),
            CommentRemovalState::Visible => self.deletion.is_none(),
        };
        self.sequence > 0 && is_deletion_expected
    }
}

pub(super) async fn record_removal_event(
    connection: &mut PgConnection,
    comment: CommentId,
    state: CommentRemovalState,
    deletion: Option<CommentDeletion>,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    repository::append_removal_event(connection, id, comment, state, deletion).await?;
    enqueue_comment_removal_entry(connection, id).await?;
    Ok(id)
}

pub(crate) async fn find_comment_removal_event(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Option<CommentRemovalEvent>, sqlx::Error> {
    repository::find_removal_event(connection, id).await
}

pub(crate) async fn replay_comment_removal(
    connection: &mut PgConnection,
    actor: Option<IdentityId>,
    event: &CommentRemovalEvent,
    is_repeated: bool,
) -> Result<bool, sqlx::Error> {
    let comment = event.comment_id;
    let current = repository::lock_comment(connection, comment).await?;
    let is_new = repository::import_removal_event(connection, event).await?;
    if !is_new && !is_repeated {
        return Ok(false);
    }
    let Some(current) = current else {
        return Ok(true);
    };
    let Some(effective) = repository::find_effective_removal(connection, comment).await? else {
        return Ok(true);
    };
    let is_erased = effective.state == CommentRemovalState::Erased;
    let action = match effective.state {
        CommentRemovalState::Visible if current.deletion.is_some() && current.has_body => {
            "comment.restored"
        }
        CommentRemovalState::Hidden if current.deletion.is_none() => "comment.removed",
        CommentRemovalState::Erased if current.has_body => "comment.removed",
        _ => return Ok(true),
    };
    match effective.deletion {
        Some(deletion) => {
            let deleted_at = Some(effective.occurred_at.as_str());
            repository::mark_deleted(connection, comment, deletion, is_erased, deleted_at).await?;
        }
        None => repository::mark_restored(connection, comment).await?,
    }
    record_audit_event(
        connection,
        AuditEvent {
            actor,
            action,
            target_type: "comment",
            target_id: comment.as_uuid(),
            details: json!({
                "article_id": current.article_id,
                "author_id": current.author_identity_id,
                "state": effective.state,
                "replay_of": effective.id,
                "source": "command_line",
            }),
        },
    )
    .await?;
    Ok(true)
}

pub(crate) async fn is_comment_removal_outstanding(
    connection: &mut PgConnection,
    event: &CommentRemovalEvent,
) -> Result<bool, sqlx::Error> {
    if !repository::holds_removal_event(connection, event).await? {
        return Ok(true);
    }
    let Some(current) = repository::lock_comment(connection, event.comment_id).await? else {
        return Ok(false);
    };
    let effective = repository::find_effective_removal(connection, event.comment_id).await?;
    Ok(match effective.map(|effective| effective.state) {
        Some(CommentRemovalState::Erased) => current.has_body || current.deletion.is_none(),
        Some(CommentRemovalState::Hidden) => current.deletion.is_none(),
        Some(CommentRemovalState::Visible) => false,
        None => true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_deletions_that_fit_the_state() {
        let event = |sequence, state, deletion| CommentRemovalEvent {
            id: Uuid::now_v7(),
            comment_id: CommentId::from(Uuid::now_v7()),
            sequence,
            state,
            deletion,
            occurred_at: String::new(),
        };
        let author = Some(CommentDeletion::Author);
        let moderator = Some(CommentDeletion::Moderator);

        for (state, deletion) in [
            (CommentRemovalState::Hidden, moderator),
            (CommentRemovalState::Erased, moderator),
            (CommentRemovalState::Erased, author),
            (CommentRemovalState::Visible, None),
        ] {
            assert!(event(1, state, deletion).is_consistent());
            assert!(!event(0, state, deletion).is_consistent());
        }
        for (state, deletion) in [
            (CommentRemovalState::Hidden, author),
            (CommentRemovalState::Hidden, None),
            (CommentRemovalState::Erased, None),
            (CommentRemovalState::Visible, moderator),
        ] {
            assert!(!event(1, state, deletion).is_consistent());
        }
    }
}

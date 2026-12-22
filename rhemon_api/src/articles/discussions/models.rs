// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Deserialize, Serialize, Serializer};
use serde_json::value::RawValue;
use uuid::{Uuid, Variant};

use crate::{
    accounts::IdentityId,
    articles::{ArticleId, ArticleReference},
    moderation::ActorReference,
    pagination::TimestampCursor,
};

const CLIENT_ID_VERSION: usize = 7;
const MAX_THREADS_PER_PAGE: u8 = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub(crate) struct CommentId(Uuid);

impl CommentId {
    pub(crate) fn as_uuid(&self) -> Uuid {
        self.0
    }

    pub(super) fn from_client(id: Uuid) -> Option<Self> {
        let is_accepted =
            id.get_version_num() == CLIENT_ID_VERSION && id.get_variant() == Variant::RFC4122;
        is_accepted.then_some(Self(id))
    }
}

impl From<Uuid> for CommentId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum CommentDeletion {
    Author,
    Moderator,
}

#[derive(Debug, Serialize)]
pub(in crate::articles) struct CommentAuthor {
    pub(super) id: IdentityId,
    pub(super) username: String,
}

#[derive(Debug, Serialize)]
pub(in crate::articles) struct Comment {
    pub(super) id: CommentId,
    pub(super) article_id: ArticleId,
    pub(super) parent_id: Option<CommentId>,
    pub(super) author: Option<CommentAuthor>,
    pub(super) body: Option<Box<RawValue>>,
    pub(super) version: i64,
    pub(super) created_at: String,
    pub(super) edited_at: Option<String>,
    pub(super) deleted: Option<CommentDeletion>,
}

#[derive(Debug, Serialize)]
pub(super) struct ModeratedComment {
    #[serde(flatten)]
    pub(super) comment: Comment,
    pub(super) deleted_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct ReplyPage {
    pub(super) comments: Vec<Comment>,
    pub(super) next_cursor: Option<CommentCursor>,
}

#[derive(Debug, Serialize)]
pub(super) struct CommentThread {
    #[serde(flatten)]
    pub(super) comment: Comment,
    pub(super) reply_count: i64,
    pub(super) replies: Vec<Comment>,
    pub(super) replies_next_cursor: Option<CommentCursor>,
}

#[derive(Serialize)]
pub(super) struct Discussion {
    pub(super) article: ArticleReference,
    #[serde(rename = "comments")]
    pub(super) threads: Vec<CommentThread>,
    pub(super) next_cursor: Option<CommentCursor>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(super) enum CommentState {
    Visible,
    Removed,
    Erased,
}

impl CommentState {
    pub(super) fn parse(input: &str) -> Option<Self> {
        match input {
            "visible" => Some(Self::Visible),
            "removed" => Some(Self::Removed),
            "erased" => Some(Self::Erased),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct CommentListFilter {
    pub(super) state: Option<CommentState>,
    pub(super) author: Option<IdentityId>,
}

#[derive(Debug, Serialize)]
pub(super) struct ListedComment {
    pub(super) id: CommentId,
    pub(super) article: ArticleReference,
    pub(super) parent_id: Option<CommentId>,
    pub(super) author: ActorReference,
    pub(super) created_at: String,
    pub(super) edited_at: Option<String>,
    pub(super) state: CommentState,
    pub(super) deleted: Option<CommentDeletion>,
    pub(super) deleted_at: Option<String>,
    pub(super) excerpt: Option<String>,
    pub(super) excerpt_truncated: Option<bool>,
}

#[derive(Debug, Serialize)]
pub(super) struct ListedCommentPage {
    pub(super) comments: Vec<ListedComment>,
    pub(super) next_cursor: Option<CommentCursor>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ThreadPageSize(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("page size must be between 1 and 25")]
pub(super) struct ThreadPageSizeError;

impl ThreadPageSize {
    pub(super) fn parse(limit: Option<&str>) -> Result<Self, ThreadPageSizeError> {
        let Some(limit) = limit else {
            return Ok(Self(MAX_THREADS_PER_PAGE));
        };
        limit
            .parse()
            .ok()
            .filter(|size| (1..=MAX_THREADS_PER_PAGE).contains(size))
            .map(Self)
            .ok_or(ThreadPageSizeError)
    }

    pub(super) fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CommentCursor {
    pub(super) created_at_micros: i64,
    pub(super) id: CommentId,
}

impl CommentCursor {
    pub(super) fn parse(input: &str) -> Option<Self> {
        TimestampCursor::parse(input).map(|cursor| Self {
            created_at_micros: cursor.micros,
            id: CommentId(cursor.id),
        })
    }
}

impl Serialize for CommentCursor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&TimestampCursor {
            micros: self.created_at_micros,
            id: self.id.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_the_number_of_threads_per_page() {
        assert_eq!(ThreadPageSize::parse(None), Ok(ThreadPageSize(25)));
        assert_eq!(ThreadPageSize::parse(Some("1")), Ok(ThreadPageSize(1)));
        assert_eq!(ThreadPageSize::parse(Some("25")), Ok(ThreadPageSize(25)));
        for rejected in ["0", "26", "-1", "", "ten"] {
            assert_eq!(
                ThreadPageSize::parse(Some(rejected)),
                Err(ThreadPageSizeError)
            );
        }
    }

    #[test]
    fn accepts_only_version_7_identifiers_from_clients() {
        let id = Uuid::now_v7();
        let version_4 = Uuid::from_u128(0x9c5b_94b1_35ad_49bb_b118_8e8f_c24a_bf80);

        assert_eq!(CommentId::from_client(id), Some(CommentId(id)));
        for rejected in [Uuid::nil(), Uuid::max(), version_4] {
            assert_eq!(CommentId::from_client(rejected), None);
        }
    }
}

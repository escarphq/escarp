// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use serde::{Serialize, Serializer};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    Media, MediaId, MediaStatus, MediaVisibility, repository,
    service::{FindMediaError, check_access},
};
use crate::{
    accounts::IdentityId,
    pagination::{PageSize, TimestampCursor},
};

pub const MAX_RESOLVED_MEDIA: usize = 100;
const MAX_SEARCH_CHARACTERS: usize = 100;
const MAX_SEARCH_TERMS: usize = 8;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnMediaFilter {
    pub status: Option<MediaStatus>,
    pub visibility: Option<MediaVisibility>,
    pub search: Option<MediaSearch>,
}

#[derive(Debug, Clone)]
pub struct OwnMediaPage {
    pub media: Vec<Media>,
    pub next_cursor: Option<MediaId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicMediaCursor(TimestampCursor);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("cursor must be a value returned as next_cursor")]
pub struct PublicMediaCursorError;

impl PublicMediaCursor {
    pub fn parse(input: &str) -> Result<Self, PublicMediaCursorError> {
        TimestampCursor::parse(input)
            .map(Self)
            .ok_or(PublicMediaCursorError)
    }
}

impl fmt::Display for PublicMediaCursor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl Serialize for PublicMediaCursor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[derive(Debug, Clone)]
pub struct PublicMediaPage {
    pub media: Vec<Media>,
    pub next_cursor: Option<PublicMediaCursor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaSearch {
    terms: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("search must not be longer than 100 characters")]
pub struct MediaSearchError;

impl MediaSearch {
    pub fn parse(input: &str) -> Result<Option<Self>, MediaSearchError> {
        let input = input.trim();
        if input.is_empty() {
            return Ok(None);
        }
        if input.chars().count() > MAX_SEARCH_CHARACTERS {
            return Err(MediaSearchError);
        }
        let terms = input
            .split(|character: char| !character.is_alphanumeric())
            .filter(|term| !term.is_empty())
            .take(MAX_SEARCH_TERMS)
            .map(str::to_lowercase)
            .collect();
        Ok(Some(Self { terms }))
    }

    fn prefix_query(&self) -> Option<String> {
        if self.terms.is_empty() {
            return None;
        }
        let terms: Vec<String> = self.terms.iter().map(|term| format!("{term}:*")).collect();
        Some(terms.join(" & "))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaIdList(Vec<MediaId>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MediaIdListError {
    #[error("ids must not list more than 100 media identifiers")]
    TooMany,
    #[error("ids must be media identifiers separated by commas")]
    Malformed,
}

impl MediaIdList {
    pub fn parse(input: &str) -> Result<Self, MediaIdListError> {
        let ids = input
            .split(',')
            .map(|entry| MediaId::parse(entry.trim()).ok_or(MediaIdListError::Malformed))
            .collect::<Result<Vec<_>, _>>()?;
        Self::from_ids(ids)
    }

    pub(crate) fn from_ids(
        candidates: impl IntoIterator<Item = MediaId>,
    ) -> Result<Self, MediaIdListError> {
        let mut ids: Vec<MediaId> = Vec::new();
        for id in candidates {
            if ids.contains(&id) {
                continue;
            }
            if ids.len() == MAX_RESOLVED_MEDIA {
                return Err(MediaIdListError::TooMany);
            }
            ids.push(id);
        }
        Ok(Self(ids))
    }

    pub fn as_slice(&self) -> &[MediaId] {
        &self.0
    }
}

#[derive(Debug, Clone)]
pub enum MediaResolution {
    Available(Box<Media>),
    Removed,
    Missing,
}

#[derive(Debug, Clone)]
pub struct ResolvedMedia {
    pub id: MediaId,
    pub resolution: MediaResolution,
}

#[derive(Debug, thiserror::Error)]
pub enum DeleteMediaError {
    #[error("the media does not exist")]
    NotFound,
    #[error("the media has been removed")]
    Removed,
    #[error("published media cannot be deleted")]
    Published,
    #[error("the media is still being uploaded or processed")]
    Processing,
    #[error("the media is referenced by drafts or a profile document; remove it from them first")]
    InUse {
        drafts: Vec<Uuid>,
        profile_document: bool,
    },
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub async fn list_own_media(
    db: &PgPool,
    owner: IdentityId,
    filter: &OwnMediaFilter,
    after: Option<MediaId>,
    page_size: PageSize,
) -> Result<OwnMediaPage, sqlx::Error> {
    let limit = usize::from(page_size.get());
    let query = match &filter.search {
        None => None,
        Some(search) => match search.prefix_query() {
            Some(query) => Some(query),
            None => {
                return Ok(OwnMediaPage {
                    media: Vec::new(),
                    next_cursor: None,
                });
            }
        },
    };
    let mut media = repository::list_own_media(
        db,
        owner,
        filter.status,
        filter.visibility,
        query.as_deref(),
        after,
        i64::from(page_size.get()) + 1,
    )
    .await?;
    let next_cursor = if media.len() > limit {
        media.truncate(limit);
        media.last().map(|last| last.id)
    } else {
        None
    };
    attach_variants(db, &mut media).await?;
    Ok(OwnMediaPage { media, next_cursor })
}

pub async fn list_public_media(
    db: &PgPool,
    search: Option<&MediaSearch>,
    after: Option<PublicMediaCursor>,
    page_size: PageSize,
) -> Result<PublicMediaPage, sqlx::Error> {
    let limit = usize::from(page_size.get());
    let fetch = i64::from(page_size.get()) + 1;
    let before = after.map(|cursor| (cursor.0.micros, cursor.0.id));
    let mut rows = match search {
        None => repository::list_public_media(db, before, fetch).await?,
        Some(search) => match search.prefix_query() {
            Some(query) => repository::search_public_media(db, &query, before, fetch).await?,
            None => Vec::new(),
        },
    };
    let next_cursor = if rows.len() > limit {
        rows.truncate(limit);
        rows.last().map(|(media, micros)| {
            PublicMediaCursor(TimestampCursor {
                micros: *micros,
                id: media.id.as_uuid(),
            })
        })
    } else {
        None
    };
    let mut media: Vec<Media> = rows.into_iter().map(|(media, _)| media).collect();
    attach_variants(db, &mut media).await?;
    Ok(PublicMediaPage { media, next_cursor })
}

pub async fn resolve_media(
    db: &PgPool,
    ids: &MediaIdList,
    viewer: Option<IdentityId>,
) -> Result<Vec<ResolvedMedia>, sqlx::Error> {
    let found = repository::find_media_by_ids(db, ids.as_slice()).await?;
    let mut visible: Vec<Media> = Vec::new();
    let mut removed: Vec<MediaId> = Vec::new();
    for media in found {
        match check_access(&media, viewer) {
            Ok(()) => visible.push(media),
            Err(FindMediaError::Removed) => removed.push(media.id),
            Err(_) => {}
        }
    }
    attach_variants(db, &mut visible).await?;
    Ok(ids
        .as_slice()
        .iter()
        .map(|id| {
            let resolution = if let Some(index) = visible.iter().position(|media| media.id == *id) {
                MediaResolution::Available(Box::new(visible.swap_remove(index)))
            } else if removed.contains(id) {
                MediaResolution::Removed
            } else {
                MediaResolution::Missing
            };
            ResolvedMedia {
                id: *id,
                resolution,
            }
        })
        .collect())
}

pub async fn delete_media(
    db: &PgPool,
    owner: IdentityId,
    id: MediaId,
) -> Result<(), DeleteMediaError> {
    let mut transaction = db.begin().await?;
    let candidate = repository::lock_deletion_candidate(&mut transaction, id)
        .await?
        .filter(|candidate| candidate.owner_id == owner)
        .ok_or(DeleteMediaError::NotFound)?;
    match MediaStatus::parse(&candidate.status) {
        Some(MediaStatus::Removed) => return Err(DeleteMediaError::Removed),
        Some(MediaStatus::Ready | MediaStatus::Failed) => {}
        _ => return Err(DeleteMediaError::Processing),
    }
    if MediaVisibility::parse(&candidate.visibility) != Some(MediaVisibility::Unpublished)
        || repository::has_revision_references(&mut transaction, id).await?
    {
        return Err(DeleteMediaError::Published);
    }
    let drafts = repository::find_referencing_drafts(&mut transaction, id).await?;
    let profile_document =
        repository::has_profile_document_references(&mut transaction, id).await?;
    if profile_document || !drafts.is_empty() {
        return Err(DeleteMediaError::InUse {
            drafts,
            profile_document,
        });
    }
    repository::delete_media(&mut transaction, id).await?;
    transaction.commit().await?;
    Ok(())
}

pub(super) async fn attach_variants(db: &PgPool, media: &mut [Media]) -> Result<(), sqlx::Error> {
    let ready: Vec<MediaId> = media
        .iter()
        .filter(|media| media.status == MediaStatus::Ready)
        .map(|media| media.id)
        .collect();
    for (media_id, variant) in repository::find_variants_of(db, &ready).await? {
        if let Some(media) = media.iter_mut().find(|media| media.id == media_id) {
            media.variants.push(variant);
        }
    }
    for media in media.iter_mut() {
        media.variants.sort_by_key(|variant| variant.name);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_prefix_queries_from_words_only() {
        let search = MediaSearch::parse("  Mount  Everest's   north-face & (2024) ")
            .unwrap()
            .unwrap();
        assert_eq!(
            search.prefix_query().as_deref(),
            Some("mount:* & everest:* & s:* & north:* & face:* & 2024:*")
        );
        assert_eq!(MediaSearch::parse("   "), Ok(None));
        assert_eq!(
            MediaSearch::parse("!!! :* &|")
                .unwrap()
                .unwrap()
                .prefix_query(),
            None
        );
        assert_eq!(MediaSearch::parse(&"a".repeat(101)), Err(MediaSearchError));
        let many = MediaSearch::parse("a b c d e f g h i j").unwrap().unwrap();
        assert_eq!(many.terms.len(), MAX_SEARCH_TERMS);
    }

    #[test]
    fn parses_bounded_identifier_lists() {
        let first = Uuid::now_v7();
        let second = Uuid::now_v7();
        let list = MediaIdList::parse(&format!("{first}, {second},{first}")).unwrap();
        assert_eq!(
            list.as_slice(),
            &[MediaId::from(first), MediaId::from(second)]
        );
        assert_eq!(MediaIdList::parse(""), Err(MediaIdListError::Malformed));
        assert_eq!(
            MediaIdList::parse(&format!("{first},not-an-id")),
            Err(MediaIdListError::Malformed)
        );
        let hundred: Vec<String> = (0..MAX_RESOLVED_MEDIA)
            .map(|_| Uuid::now_v7().to_string())
            .collect();
        assert!(MediaIdList::parse(&hundred.join(",")).is_ok());
        let too_many = format!("{},{}", hundred.join(","), Uuid::now_v7());
        assert_eq!(
            MediaIdList::parse(&too_many),
            Err(MediaIdListError::TooMany)
        );
    }

    #[test]
    fn round_trips_public_media_cursors() {
        let cursor = PublicMediaCursor(TimestampCursor {
            micros: 1_797_552_000_123_456,
            id: Uuid::now_v7(),
        });
        assert_eq!(PublicMediaCursor::parse(&cursor.to_string()), Ok(cursor));
        assert_eq!(
            PublicMediaCursor::parse("nonsense"),
            Err(PublicMediaCursorError)
        );
    }
}

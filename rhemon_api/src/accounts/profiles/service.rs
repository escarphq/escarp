// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    Biography, DisplayName,
    models::{Avatar, OwnProfile, OwnProfileRow, PublicUser},
    repository,
};
use crate::{
    accounts::{
        AccountRestricted, ContributionError, IdentityId, IdentityKind, Username,
        badges::{PublicBadge, list_held_badges},
        bots::find_public_bot,
        require_unrestricted,
    },
    media::{
        FindMediaError, MediaId, MediaReferenceError, find_visible_media, publish_replacing_media,
        unpublish_unused_media, variant_views,
    },
};

const BEGIN_READ_SNAPSHOT: &str = "BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY";

pub(super) struct ProfileChanges {
    pub(super) display_name: Option<DisplayName>,
    pub(super) biography: Option<Biography>,
    pub(super) avatar: Option<Option<MediaId>>,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum UpdateProfileError {
    #[error("the profile does not exist")]
    NotFound,
    #[error("the profile has changed since this version")]
    StaleVersion { current: i64 },
    #[error("the avatar must be available media of this account")]
    UnavailableMedia(MediaId),
    #[error("the avatar media is not processed yet")]
    MediaNotReady(MediaId),
    #[error("the avatar media is not released for publication")]
    MediaNotReleased(MediaId),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<MediaReferenceError> for UpdateProfileError {
    fn from(error: MediaReferenceError) -> Self {
        match error {
            MediaReferenceError::Unavailable(id) => Self::UnavailableMedia(id),
            MediaReferenceError::NotReady(id) => Self::MediaNotReady(id),
            MediaReferenceError::NotReleased(id) => Self::MediaNotReleased(id),
            MediaReferenceError::Database(error) => Self::Database(error),
        }
    }
}

impl From<ContributionError> for UpdateProfileError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::Restricted(restricted) => restricted.into(),
            ContributionError::Database(error) => Self::Database(error),
        }
    }
}

pub(super) async fn find_own_profile(
    db: &PgPool,
    identity: IdentityId,
) -> Result<Option<OwnProfile>, sqlx::Error> {
    let mut snapshot = db.begin_with(BEGIN_READ_SNAPSHOT).await?;
    let Some(row) = repository::find_own_profile(&mut snapshot, identity).await? else {
        return Ok(None);
    };
    let profile = own_profile(&mut snapshot, row).await?;
    snapshot.commit().await?;
    Ok(Some(profile))
}

pub(super) async fn update_own_profile(
    db: &PgPool,
    identity: IdentityId,
    version: i64,
    changes: &ProfileChanges,
) -> Result<OwnProfile, UpdateProfileError> {
    let mut transaction = db.begin().await?;
    require_unrestricted(&mut transaction, identity).await?;
    let current = repository::lock_profile(&mut transaction, identity)
        .await?
        .ok_or(UpdateProfileError::NotFound)?;
    if current.version != version {
        return Err(UpdateProfileError::StaleVersion {
            current: current.version,
        });
    }
    if let Some(avatar) = changes.avatar {
        publish_replacing_media(&mut transaction, identity, current.avatar, avatar).await?;
    }
    let row = repository::update_profile(&mut transaction, identity, changes).await?;
    if let (Some(_), Some(replaced)) = (changes.avatar, current.avatar) {
        unpublish_unused_media(&mut transaction, &[replaced]).await?;
    }
    let profile = own_profile(&mut transaction, row).await?;
    transaction.commit().await?;
    Ok(profile)
}

pub(super) async fn find_public_user(
    db: &PgPool,
    username: &Username,
) -> Result<Option<PublicUser>, sqlx::Error> {
    let mut snapshot = db.begin_with(BEGIN_READ_SNAPSHOT).await?;
    let Some(row) = repository::find_public_user(&mut snapshot, username).await? else {
        return Ok(None);
    };
    let Some(kind) = IdentityKind::parse(&row.kind) else {
        return Ok(None);
    };
    let badges = list_held_badges(&mut *snapshot, row.id, kind).await?;
    let avatar = find_avatar(&mut snapshot, row.avatar_media_id).await?;
    let bot = match kind {
        IdentityKind::Bot => find_public_bot(&mut snapshot, row.id).await?,
        IdentityKind::User | IdentityKind::Organization | IdentityKind::System => None,
    };
    snapshot.commit().await?;
    Ok(Some(PublicUser {
        default_avatar_color: row.id.into(),
        avatar,
        username: row.username,
        display_name: row.display_name,
        biography: row.biography,
        registered_at: row.registered_at,
        badges: badges.iter().map(PublicBadge::from).collect(),
        bot,
    }))
}

async fn own_profile(
    connection: &mut PgConnection,
    row: OwnProfileRow,
) -> Result<OwnProfile, sqlx::Error> {
    Ok(OwnProfile {
        default_avatar_color: row.id.into(),
        avatar: find_avatar(connection, row.avatar_media_id).await?,
        username: row.username,
        display_name: row.display_name,
        biography: row.biography,
        version: row.version,
    })
}

async fn find_avatar(
    connection: &mut PgConnection,
    media_id: Option<Uuid>,
) -> Result<Option<Avatar>, sqlx::Error> {
    let Some(media_id) = media_id else {
        return Ok(None);
    };
    match find_visible_media(connection, MediaId::from(media_id), None).await {
        Ok(media) => Ok(Some(Avatar {
            media_id: media.id,
            attribution: media.attribution,
            variants: variant_views(media.id, media.variants),
        })),
        Err(FindMediaError::NotFound | FindMediaError::Removed) => Ok(None),
        Err(FindMediaError::Database(error)) => Err(error),
    }
}

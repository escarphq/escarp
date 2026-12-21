// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use sqlx::{PgConnection, PgExecutor, PgPool};

use super::{
    catalog::Badge,
    models::{BadgeAward, BadgeRevocation, HeldBadge},
    repository::{self, HeldBadgeRow, NewAwardRow},
};
use crate::{
    accounts::{
        AccountRestricted, ContributionError, IdentityId, IdentityKind, require_unrestricted,
    },
    database::violated_unique_constraint,
};

pub const MAX_FEATURED_BADGES: usize = 3;
const MAX_NOTE_CHARACTERS: usize = 500;
const CURRENT_AWARD_CONSTRAINT: &str = "identity_badges_current_key";

#[derive(Debug, thiserror::Error)]
pub enum AwardBadgeError {
    #[error("this badge is derived from the account and cannot be awarded")]
    NotAwardable,
    #[error("permanent badges cannot expire")]
    PermanentBadgeCannotExpire,
    #[error("the validity period must be positive")]
    InvalidValidity,
    #[error("the note must be between 1 and 500 characters without control characters")]
    InvalidNote,
    #[error("the identity does not exist")]
    UnknownIdentity,
    #[error("the identity already holds this badge")]
    AlreadyAwarded,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum RevokeBadgeError {
    #[error("a revocation requires a note between 1 and 500 characters without control characters")]
    InvalidNote,
    #[error("the identity does not exist")]
    UnknownIdentity,
    #[error("the identity does not hold this badge")]
    NotAwarded,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum FeatureBadgesError {
    #[error("at most 3 badges can be shown next to the name")]
    TooMany,
    #[error("each badge can only be selected once")]
    Duplicate,
    #[error("only badges held by the account that are not official can be selected")]
    NotSelectable,
    #[error("the identity does not exist")]
    UnknownIdentity,
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<ContributionError> for FeatureBadgesError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::Restricted(restricted) => restricted.into(),
            ContributionError::Database(error) => Self::Database(error),
        }
    }
}

pub async fn award_badge(
    connection: &mut PgConnection,
    award: BadgeAward,
) -> Result<(), AwardBadgeError> {
    if !award.badge.is_awardable() {
        return Err(AwardBadgeError::NotAwardable);
    }
    if award.valid_for.is_some() && award.badge.is_permanent() {
        return Err(AwardBadgeError::PermanentBadgeCannotExpire);
    }
    if award.valid_for.is_some_and(|validity| validity.is_zero()) {
        return Err(AwardBadgeError::InvalidValidity);
    }
    let note = match award.note.as_deref() {
        Some(note) => Some(parse_note(note).ok_or(AwardBadgeError::InvalidNote)?),
        None => None,
    };

    if repository::lock_identity(connection, award.identity)
        .await?
        .is_none()
    {
        return Err(AwardBadgeError::UnknownIdentity);
    }
    match repository::find_current_award_is_active(connection, award.identity, award.badge).await? {
        Some(true) => return Err(AwardBadgeError::AlreadyAwarded),
        Some(false) => {
            repository::supersede_current_award(connection, award.identity, award.badge).await?
        }
        None => {}
    }
    repository::insert_award(
        connection,
        NewAwardRow {
            identity: award.identity,
            badge: award.badge,
            origin: award.origin,
            valid_for: award.valid_for,
            note,
        },
    )
    .await
    .map_err(|error| {
        if violated_unique_constraint(&error) == Some(CURRENT_AWARD_CONSTRAINT) {
            AwardBadgeError::AlreadyAwarded
        } else {
            AwardBadgeError::Database(error)
        }
    })
}

pub async fn revoke_badge(
    connection: &mut PgConnection,
    revocation: BadgeRevocation,
) -> Result<(), RevokeBadgeError> {
    let note = parse_note(&revocation.note).ok_or(RevokeBadgeError::InvalidNote)?;
    if repository::lock_identity(connection, revocation.identity)
        .await?
        .is_none()
    {
        return Err(RevokeBadgeError::UnknownIdentity);
    }
    let revoked = repository::revoke_current_award(
        connection,
        revocation.identity,
        revocation.badge,
        revocation.revoked_by,
        note,
    )
    .await?;
    if !revoked {
        return Err(RevokeBadgeError::NotAwarded);
    }
    Ok(())
}

pub async fn list_held_badges(
    executor: impl PgExecutor<'_>,
    identity: IdentityId,
    kind: IdentityKind,
) -> Result<Vec<HeldBadge>, sqlx::Error> {
    let rows = repository::find_held_badges(executor, identity).await?;
    Ok(collect_held_badges(rows, kind))
}

pub(crate) async fn feature_badges(
    pool: &PgPool,
    identity: IdentityId,
    selection: &[String],
) -> Result<Vec<HeldBadge>, FeatureBadgesError> {
    if selection.len() > MAX_FEATURED_BADGES {
        return Err(FeatureBadgesError::TooMany);
    }
    let unique: BTreeSet<&str> = selection.iter().map(String::as_str).collect();
    if unique.len() != selection.len() {
        return Err(FeatureBadgesError::Duplicate);
    }

    let mut transaction = pool.begin().await?;
    require_unrestricted(&mut transaction, identity).await?;
    let kind = repository::lock_identity(&mut transaction, identity)
        .await?
        .ok_or(FeatureBadgesError::UnknownIdentity)?;
    let held = list_held_badges(&mut *transaction, identity, kind).await?;
    let selectable = unique.iter().all(|key| {
        held.iter()
            .any(|held| held.badge.key() == *key && !held.badge.is_official())
    });
    if !selectable {
        return Err(FeatureBadgesError::NotSelectable);
    }
    let featured: Vec<&str> = unique.into_iter().collect();
    repository::set_featured_badges(&mut transaction, identity, &featured).await?;
    let updated = list_held_badges(&mut *transaction, identity, kind).await?;
    transaction.commit().await?;
    Ok(updated)
}

fn collect_held_badges(rows: Vec<HeldBadgeRow>, kind: IdentityKind) -> Vec<HeldBadge> {
    let mut held: Vec<HeldBadge> = rows
        .into_iter()
        .filter_map(|row| {
            let badge = Badge::parse(&row.badge).filter(|badge| badge.is_awardable())?;
            Some(HeldBadge {
                badge,
                awarded_at: Some(row.awarded_at),
                expires_at: row.expires_at,
                featured: row.featured && !badge.is_official(),
            })
        })
        .collect();
    if kind == IdentityKind::Bot {
        held.push(HeldBadge {
            badge: Badge::Bot,
            awarded_at: None,
            expires_at: None,
            featured: false,
        });
    }
    held.sort_by_key(|held| held.badge);
    held
}

fn parse_note(input: &str) -> Option<&str> {
    let note = input.trim();
    let length = note.chars().count();
    let valid = (1..=MAX_NOTE_CHARACTERS).contains(&length)
        && !note.chars().any(|character| character.is_control());
    valid.then_some(note)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(badge: &str, featured: bool) -> HeldBadgeRow {
        HeldBadgeRow {
            badge: badge.to_owned(),
            awarded_at: "2026-12-18T12:00:00Z".to_owned(),
            expires_at: None,
            featured,
        }
    }

    #[test]
    fn derives_the_bot_badge_from_the_identity_kind() {
        let user = collect_held_badges(vec![row("bot", false)], IdentityKind::User);
        let bot = collect_held_badges(Vec::new(), IdentityKind::Bot);

        assert!(user.is_empty());
        assert_eq!(bot.len(), 1);
        assert_eq!(bot[0].badge, Badge::Bot);
        assert!(bot[0].shown_with_name());
    }

    #[test]
    fn skips_unknown_badges_and_sorts_by_catalog_order() {
        let held = collect_held_badges(
            vec![
                row("summit", true),
                row("translator", true),
                row("founder", true),
                row("staff", false),
                row("summit_pioneer", false),
            ],
            IdentityKind::User,
        );

        let badges: Vec<Badge> = held.iter().map(|held| held.badge).collect();
        assert_eq!(
            badges,
            [
                Badge::Staff,
                Badge::SummitPioneer,
                Badge::Translator,
                Badge::Summit
            ]
        );
    }

    #[test]
    fn always_shows_official_badges_with_the_name() {
        let held = collect_held_badges(
            vec![row("staff", false), row("studio_creator", false)],
            IdentityKind::User,
        );

        assert!(held[0].shown_with_name());
        assert!(!held[1].shown_with_name());
    }

    #[test]
    fn validates_notes() {
        assert_eq!(parse_note("  Corrected award  "), Some("Corrected award"));
        assert_eq!(parse_note("   "), None);
        assert_eq!(parse_note("line\nbreak"), None);
        assert!(parse_note(&"a".repeat(500)).is_some());
        assert_eq!(parse_note(&"a".repeat(501)), None);
    }
}

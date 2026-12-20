// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

use crate::accounts::IdentityId;

const COLOR_MASK: u8 = 0b111;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub(crate) struct DefaultAvatarColor(u8);

impl DefaultAvatarColor {
    fn from_uuid(id: Uuid) -> Self {
        let [.., random_byte] = id.into_bytes();
        Self(random_byte & COLOR_MASK)
    }
}

impl From<IdentityId> for DefaultAvatarColor {
    fn from(id: IdentityId) -> Self {
        Self::from_uuid(id.as_uuid())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_color_of_existing_accounts() {
        for (id, color) in [
            ("0198f2d0-0000-7000-8000-000000000000", 0),
            ("0198f2d0-0000-7000-8000-000000000007", 7),
            ("0198f2d0-0000-7000-8000-000000000008", 0),
            ("0198f2d0-5a3b-7c11-9e42-7b1f0c9d44e5", 5),
            ("0198f2d0-5a3b-7c11-9e42-7b1f0c9d443a", 2),
            ("0198f2d0-5a3b-7c11-9e42-7b1f0c9d44ff", 7),
        ] {
            let id = Uuid::parse_str(id).unwrap();

            assert_eq!(DefaultAvatarColor::from_uuid(id), DefaultAvatarColor(color));
        }
    }

    #[test]
    fn does_not_depend_on_the_registration_time() {
        let earlier = Uuid::parse_str("0198f2d0-0000-7000-8000-000000000003").unwrap();
        let later = Uuid::parse_str("019a0000-ffff-7000-8000-000000000003").unwrap();

        assert_eq!(
            DefaultAvatarColor::from_uuid(earlier),
            DefaultAvatarColor::from_uuid(later)
        );
    }
}

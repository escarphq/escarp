// SPDX-License-Identifier: AGPL-3.0-only

use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub(super) struct UserEmailId(Uuid);

impl UserEmailId {
    pub(super) fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_version_7_identifiers() {
        assert_eq!(UserEmailId::generate().0.get_version_num(), 7);
    }
}

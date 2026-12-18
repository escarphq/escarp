// SPDX-License-Identifier: AGPL-3.0-only

use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct UserEmailId(Uuid);

impl UserEmailId {
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_version_7_identifiers() {
        assert_eq!(UserEmailId::generate().as_uuid().get_version_num(), 7);
    }
}

// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

use super::token::SessionToken;
use crate::accounts::IdentityId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub(crate) struct SessionId(Uuid);

impl SessionId {
    pub(super) fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    pub(super) fn parse(input: &str) -> Option<Self> {
        Uuid::try_parse(input).ok().map(Self)
    }
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(crate) struct SessionSummary {
    pub(crate) id: SessionId,
    pub(crate) user_agent: Option<String>,
    pub(crate) created_at: String,
    pub(crate) last_seen_at: String,
    pub(crate) expires_at: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct SessionView {
    #[serde(flatten)]
    pub(crate) summary: SessionSummary,
    pub(crate) current: bool,
}

#[derive(Debug)]
pub(crate) struct AuthenticatedSession {
    pub(crate) id: SessionId,
    pub(crate) user_id: IdentityId,
    pub(crate) token: SessionToken,
}

#[derive(Debug)]
pub(crate) struct StartedSession {
    pub(crate) token: SessionToken,
    pub(crate) summary: SessionSummary,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_version_7_identifiers() {
        assert_eq!(SessionId::generate().0.get_version_num(), 7);
    }

    #[test]
    fn parses_only_uuids() {
        let id = SessionId::generate();

        assert_eq!(SessionId::parse(&id.0.to_string()), Some(id));
        assert_eq!(SessionId::parse("current"), None);
    }
}

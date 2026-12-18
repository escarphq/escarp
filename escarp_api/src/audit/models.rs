// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use crate::accounts::IdentityId;

pub(crate) struct AuditEvent {
    pub(crate) actor: Option<IdentityId>,
    pub(crate) action: &'static str,
    pub(crate) target_type: &'static str,
    pub(crate) target_id: Uuid,
    pub(crate) details: Value,
}

#[derive(Debug, Serialize)]
pub(crate) struct AuditEntry {
    pub(crate) id: Uuid,
    pub(crate) occurred_at: String,
    pub(crate) action: String,
    pub(crate) actor: Option<AuditActor>,
    pub(crate) target: AuditTarget,
    pub(crate) details: Value,
}

#[derive(Debug, Serialize)]
pub(crate) struct AuditActor {
    pub(crate) id: Uuid,
    pub(crate) username: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct AuditTarget {
    #[serde(rename = "type")]
    pub(crate) target_type: String,
    pub(crate) id: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) username: Option<String>,
}

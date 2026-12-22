// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use serde::{Serialize, Serializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Permission {
    AccountsAdmit,
    AccountsRestrict,
    ArticlesEditProtected,
    ArticlesProtect,
    AuditLogRead,
    BotsManage,
    ContentRedact,
    DiscussionsModerate,
    InstanceConfigure,
    InvitationsManage,
    MediaRemove,
    ReportsManage,
    RolesAssign,
    RolesManage,
    SystemView,
}

impl Permission {
    pub const ALL: [Self; 15] = [
        Self::AccountsAdmit,
        Self::AccountsRestrict,
        Self::ArticlesEditProtected,
        Self::ArticlesProtect,
        Self::AuditLogRead,
        Self::BotsManage,
        Self::ContentRedact,
        Self::DiscussionsModerate,
        Self::InstanceConfigure,
        Self::InvitationsManage,
        Self::MediaRemove,
        Self::ReportsManage,
        Self::RolesAssign,
        Self::RolesManage,
        Self::SystemView,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::RolesManage => "roles.manage",
            Self::RolesAssign => "roles.assign",
            Self::AuditLogRead => "audit_log.read",
            Self::BotsManage => "bots.manage",
            Self::MediaRemove => "media.remove",
            Self::ContentRedact => "content.redact",
            Self::DiscussionsModerate => "discussions.moderate",
            Self::ReportsManage => "reports.manage",
            Self::AccountsAdmit => "accounts.admit",
            Self::AccountsRestrict => "accounts.restrict",
            Self::InstanceConfigure => "instance.configure",
            Self::InvitationsManage => "invitations.manage",
            Self::ArticlesEditProtected => "articles.edit_protected",
            Self::ArticlesProtect => "articles.protect",
            Self::SystemView => "system.view",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::RolesManage => "Create, rename and delete roles and change their permissions.",
            Self::RolesAssign => "Assign roles to accounts and remove them.",
            Self::AuditLogRead => "Read the audit log.",
            Self::BotsManage => {
                "Grant and revoke bot capabilities, disable, enable and retire bots."
            }
            Self::MediaRemove => "Remove media so that it is no longer delivered.",
            Self::ContentRedact => "Irreversibly redact published content from stored history.",
            Self::DiscussionsModerate => "Remove and restore comments in discussions.",
            Self::ReportsManage => "Read and process reports, including their case files.",
            Self::AccountsAdmit => "Admit accounts to a private instance and withdraw admissions.",
            Self::InstanceConfigure => "Change who can read the instance and who can register.",
            Self::InvitationsManage => "Create, list and revoke invitations.",
            Self::AccountsRestrict => "Restrict accounts and bots and lift restrictions.",
            Self::ArticlesEditProtected => "Change protected articles.",
            Self::ArticlesProtect => "Protect articles from changes and lift protections.",
            Self::SystemView => "View the status of the database, search and background queues.",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|permission| permission.key() == key)
    }

    pub(crate) fn all_keys() -> Vec<&'static str> {
        Self::ALL.into_iter().map(Self::key).collect()
    }
}

impl Serialize for Permission {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.key())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct PermissionSet(BTreeSet<Permission>);

impl PermissionSet {
    pub(crate) fn from_keys<'a>(keys: impl IntoIterator<Item = &'a str>) -> Self {
        Self(keys.into_iter().filter_map(Permission::parse).collect())
    }

    pub fn contains(&self, permission: Permission) -> bool {
        self.0.contains(&permission)
    }

    pub fn includes(&self, other: &Self) -> bool {
        other.0.is_subset(&self.0)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = Permission> + '_ {
        self.0.iter().copied()
    }

    pub(crate) fn keys(&self) -> Vec<&'static str> {
        self.iter().map(Permission::key).collect()
    }
}

impl FromIterator<Permission> for PermissionSet {
    fn from_iter<I: IntoIterator<Item = Permission>>(permissions: I) -> Self {
        Self(permissions.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_round_trip() {
        let keys: BTreeSet<&str> = Permission::ALL.into_iter().map(Permission::key).collect();

        assert_eq!(keys.len(), Permission::ALL.len());
        for permission in Permission::ALL {
            assert_eq!(Permission::parse(permission.key()), Some(permission));
            assert!(!permission.description().is_empty());
        }
        assert_eq!(Permission::parse("roles.manage "), None);
        assert_eq!(Permission::parse("Roles.Manage"), None);
    }

    #[test]
    fn orders_permissions_by_key() {
        let keys = Permission::all_keys();
        let mut sorted = keys.clone();
        sorted.sort_unstable();

        assert_eq!(keys, sorted);
        assert!(Permission::ALL.is_sorted());
    }

    #[test]
    fn keys_match_the_stored_format() {
        for key in Permission::all_keys() {
            let segments: Vec<&str> = key.split('.').collect();
            assert!(segments.len() >= 2, "{key}");
            assert!(segments.iter().all(|segment| {
                segment.starts_with(|character: char| character.is_ascii_lowercase())
                    && segment
                        .chars()
                        .all(|character| character.is_ascii_lowercase() || character == '_')
            }));
        }
    }

    #[test]
    fn ignores_unknown_stored_permissions() {
        let set = PermissionSet::from_keys(["roles.assign", "articles.retired"]);

        assert!(set.contains(Permission::RolesAssign));
        assert_eq!(set.iter().count(), 1);
    }

    #[test]
    fn compares_permission_sets_by_inclusion() {
        let all: PermissionSet = Permission::ALL.into_iter().collect();
        let assign: PermissionSet = [Permission::RolesAssign].into_iter().collect();

        assert!(all.includes(&assign));
        assert!(all.includes(&all));
        assert!(assign.includes(&PermissionSet::default()));
        assert!(!assign.includes(&all));
    }
}

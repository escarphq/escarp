// SPDX-License-Identifier: AGPL-3.0-only

use super::NodeKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocumentKind {
    Article,
    Profile,
}

impl DocumentKind {
    pub(super) fn root_type(self) -> &'static str {
        match self {
            Self::Article => "article",
            Self::Profile => "profile",
        }
    }

    pub(super) fn of_root(node: &NodeKind) -> Option<Self> {
        match node {
            NodeKind::Article { .. } => Some(Self::Article),
            NodeKind::Profile { .. } => Some(Self::Profile),
            _ => None,
        }
    }
}

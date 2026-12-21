// SPDX-License-Identifier: AGPL-3.0-only

use std::{fmt, str::FromStr};

use crate::document::Id;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Aspect {
    Node,
    Content,
    Structure,
    Presentation,
    Source,
    Unknown,
}

const NODE_CHANGE_ASPECTS: [Aspect; 5] = [
    Aspect::Node,
    Aspect::Content,
    Aspect::Structure,
    Aspect::Presentation,
    Aspect::Unknown,
];

impl Aspect {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Content => "content",
            Self::Structure => "structure",
            Self::Presentation => "presentation",
            Self::Source => "source",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChangeTarget {
    Node(Id),
    Source(Id),
    Document,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChangeId {
    target: ChangeTarget,
    aspect: Aspect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the change id is malformed")]
pub struct ChangeIdError;

impl ChangeId {
    pub(super) fn node(id: Id, aspect: Aspect) -> Self {
        Self {
            target: ChangeTarget::Node(id),
            aspect,
        }
    }

    pub(super) fn source(id: Id) -> Self {
        Self {
            target: ChangeTarget::Source(id),
            aspect: Aspect::Source,
        }
    }

    pub(super) fn document() -> Self {
        Self {
            target: ChangeTarget::Document,
            aspect: Aspect::Unknown,
        }
    }

    pub fn target(&self) -> ChangeTarget {
        self.target
    }

    pub fn aspect(&self) -> Aspect {
        self.aspect
    }
}

impl fmt::Display for ChangeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.target {
            ChangeTarget::Node(id) => write!(formatter, "node:{id}:{}", self.aspect.as_str()),
            ChangeTarget::Source(id) => write!(formatter, "source:{id}"),
            ChangeTarget::Document => formatter.write_str("document"),
        }
    }
}

impl FromStr for ChangeId {
    type Err = ChangeIdError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let parse_id = |id: &str| id.parse::<Id>().map_err(|_| ChangeIdError);
        if input == "document" {
            return Ok(Self::document());
        }
        if let Some(source) = input.strip_prefix("source:") {
            return parse_id(source).map(Self::source);
        }
        let (id, aspect) = input
            .strip_prefix("node:")
            .and_then(|node| node.split_once(':'))
            .ok_or(ChangeIdError)?;
        let aspect = NODE_CHANGE_ASPECTS
            .into_iter()
            .find(|candidate| candidate.as_str() == aspect)
            .ok_or(ChangeIdError)?;
        Ok(Self::node(parse_id(id)?, aspect))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "019b41a0-0000-7000-8000-000000000001";

    #[test]
    fn round_trips_every_form() {
        for input in [
            format!("node:{ID}:content"),
            format!("node:{ID}:node"),
            format!("source:{ID}"),
            "document".to_owned(),
        ] {
            assert_eq!(input.parse::<ChangeId>().unwrap().to_string(), input);
        }
    }

    #[test]
    fn rejects_malformed_ids() {
        for input in [
            "",
            "node",
            "node:x:content",
            "document:unknown",
            &format!("node:{ID}"),
            &format!("node:{ID}:source"),
            &format!("node:{ID}:content:more"),
            &format!("source:{ID}:source"),
        ] {
            assert!(input.parse::<ChangeId>().is_err(), "{input}");
        }
    }
}

// SPDX-License-Identifier: AGPL-3.0-only

use std::{fmt, str::FromStr};

use serde::{Serialize, Serializer};
use serde_json::Value;
use uuid::{Uuid, fmt::Hyphenated};

use super::{DocumentError, ErrorCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(Uuid);

impl Id {
    pub fn as_uuid(self) -> Uuid {
        self.0
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        value.as_str().and_then(parse_canonical)
    }
}

impl From<Uuid> for Id {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

impl FromStr for Id {
    type Err = DocumentError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        parse_canonical(input).ok_or_else(|| {
            DocumentError::new(
                ErrorCode::InvalidId,
                None,
                "identifiers must be lowercase hyphenated UUIDs",
            )
        })
    }
}

impl fmt::Display for Id {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0.hyphenated(), formatter)
    }
}

impl Serialize for Id {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

fn parse_canonical(input: &str) -> Option<Id> {
    if input.len() != Hyphenated::LENGTH {
        return None;
    }
    let uuid = Uuid::try_parse(input).ok()?;
    let mut buffer = Uuid::encode_buffer();
    (uuid.hyphenated().encode_lower(&mut buffer) == input).then_some(Id(uuid))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_lowercase_hyphenated_uuids() {
        let input = "0193a5c2-7b1e-7c3d-9f00-1a2b3c4d5e6f";

        assert_eq!(input.parse::<Id>().unwrap().to_string(), input);
    }

    #[test]
    fn rejects_other_uuid_forms() {
        for input in [
            "0193A5C2-7B1E-7C3D-9F00-1A2B3C4D5E6F",
            "0193a5c27b1e7c3d9f001a2b3c4d5e6f",
            "{0193a5c2-7b1e-7c3d-9f00-1a2b3c4d5e6f}",
            "urn:uuid:0193a5c2-7b1e-7c3d-9f00-1a2b3c4d5e6f",
            " 0193a5c2-7b1e-7c3d-9f00-1a2b3c4d5e6f",
            "0193a5c2-7b1e-7c3d-9f00-1a2b3c4d5e6g",
            "",
        ] {
            assert_eq!(
                input.parse::<Id>().unwrap_err().code(),
                ErrorCode::InvalidId
            );
        }
    }

    #[test]
    fn serializes_as_lowercase_hyphenated_string() {
        let id: Id = "0193a5c2-7b1e-7c3d-9f00-1a2b3c4d5e6f".parse().unwrap();

        assert_eq!(
            serde_json::to_value(id).unwrap(),
            Value::String("0193a5c2-7b1e-7c3d-9f00-1a2b3c4d5e6f".to_owned())
        );
    }
}

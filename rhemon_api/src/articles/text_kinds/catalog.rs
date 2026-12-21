// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;

use crate::error::ApiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextKind {
    #[default]
    Article,
    Essay,
    Curatorial,
    Interpretation,
    Fiction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("text_kind must be article, essay, curatorial, interpretation or fiction")]
pub struct TextKindError;

impl TextKind {
    pub fn parse(input: &str) -> Result<Self, TextKindError> {
        match input {
            "article" => Ok(Self::Article),
            "essay" => Ok(Self::Essay),
            "curatorial" => Ok(Self::Curatorial),
            "interpretation" => Ok(Self::Interpretation),
            "fiction" => Ok(Self::Fiction),
            _ => Err(TextKindError),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Article => "article",
            Self::Essay => "essay",
            Self::Curatorial => "curatorial",
            Self::Interpretation => "interpretation",
            Self::Fiction => "fiction",
        }
    }

    pub(crate) fn from_stored(stored: &str) -> Self {
        Self::parse(stored).unwrap_or_default()
    }
}

pub(crate) fn parse_requested_text_kind(input: &str) -> Result<TextKind, ApiError> {
    TextKind::parse(input).map_err(|error| ApiError::invalid_request("invalid_text_kind", error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_kind_by_its_key() {
        for kind in [
            TextKind::Article,
            TextKind::Essay,
            TextKind::Curatorial,
            TextKind::Interpretation,
            TextKind::Fiction,
        ] {
            assert_eq!(TextKind::parse(kind.as_str()), Ok(kind));
        }
    }

    #[test]
    fn rejects_unknown_kinds_and_other_spellings() {
        for input in ["", "Essay", " essay", "story", "articles"] {
            assert_eq!(TextKind::parse(input), Err(TextKindError), "{input}");
        }
    }

    #[test]
    fn reads_unknown_stored_kinds_as_article() {
        assert_eq!(TextKind::from_stored("poem"), TextKind::Article);
        assert_eq!(TextKind::from_stored("fiction"), TextKind::Fiction);
    }
}

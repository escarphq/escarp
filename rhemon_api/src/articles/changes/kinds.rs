// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Created,
    Edited,
    Restored,
    Reverted,
    Translated,
    LanguageChanged,
    AddressChanged,
    TextKindChanged,
    TranslationLinked,
    TranslationUnlinked,
}

const CHANGE_KINDS: [ChangeKind; 10] = [
    ChangeKind::Created,
    ChangeKind::Edited,
    ChangeKind::Restored,
    ChangeKind::Reverted,
    ChangeKind::Translated,
    ChangeKind::LanguageChanged,
    ChangeKind::AddressChanged,
    ChangeKind::TextKindChanged,
    ChangeKind::TranslationLinked,
    ChangeKind::TranslationUnlinked,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "kind must be a comma-separated list of created, edited, restored, reverted, \
     translated, language_changed, address_changed, text_kind_changed, translation_linked and \
     translation_unlinked"
)]
pub struct ChangeKindError;

impl ChangeKind {
    pub fn parse(input: &str) -> Result<Self, ChangeKindError> {
        CHANGE_KINDS
            .into_iter()
            .find(|kind| kind.as_str() == input)
            .ok_or(ChangeKindError)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Edited => "edited",
            Self::Restored => "restored",
            Self::Reverted => "reverted",
            Self::Translated => "translated",
            Self::LanguageChanged => "language_changed",
            Self::AddressChanged => "address_changed",
            Self::TextKindChanged => "text_kind_changed",
            Self::TranslationLinked => "translation_linked",
            Self::TranslationUnlinked => "translation_unlinked",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeKindFilter(Vec<ChangeKind>);

impl ChangeKindFilter {
    pub fn parse(input: &str) -> Result<Self, ChangeKindError> {
        let mut kinds = Vec::new();
        for kind in input.split(',') {
            let kind = ChangeKind::parse(kind)?;
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        Ok(Self(kinds))
    }

    pub(super) fn without_revisions() -> Self {
        Self(vec![
            ChangeKind::LanguageChanged,
            ChangeKind::AddressChanged,
            ChangeKind::TextKindChanged,
            ChangeKind::TranslationLinked,
            ChangeKind::TranslationUnlinked,
        ])
    }

    pub(super) fn kinds(&self) -> &[ChangeKind] {
        &self.0
    }
}

impl Default for ChangeKindFilter {
    fn default() -> Self {
        Self(CHANGE_KINDS.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn names_every_kind_the_same_way_in_filters_and_responses() {
        for kind in CHANGE_KINDS {
            assert_eq!(ChangeKind::parse(kind.as_str()), Ok(kind));
            assert_eq!(json!(kind), kind.as_str());
        }
    }

    #[test]
    fn keeps_repeated_kinds_once() {
        assert_eq!(
            ChangeKindFilter::parse("restored,created,restored")
                .unwrap()
                .kinds(),
            [ChangeKind::Restored, ChangeKind::Created]
        );
    }

    #[test]
    fn rejects_unknown_and_blank_kinds() {
        for input in [
            "",
            "unknown",
            "created,",
            "created, edited",
            "Created",
            "translated,moderated",
        ] {
            assert_eq!(
                ChangeKindFilter::parse(input),
                Err(ChangeKindError),
                "{input}"
            );
        }
    }
}

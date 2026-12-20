// SPDX-License-Identifier: AGPL-3.0-only

use super::OpenSearch;

const NAME_PREFIX: &str = "opensearch-";

#[derive(Debug, PartialEq, Eq)]
pub(super) struct IndexStructure {
    pub(super) version: u32,
    pub(super) has_languages: bool,
}

pub(super) const CURRENT_STRUCTURE: IndexStructure = IndexStructure {
    version: 2,
    has_languages: true,
};

const PREVIOUS_STRUCTURES: [IndexStructure; 1] = [IndexStructure {
    version: 1,
    has_languages: false,
}];

impl IndexStructure {
    pub(super) fn find(name: &str) -> Option<Self> {
        let version = parse_version(name)?;
        [CURRENT_STRUCTURE]
            .into_iter()
            .chain(PREVIOUS_STRUCTURES)
            .find(|structure| structure.version == version)
    }

    fn name(&self) -> String {
        format!("{NAME_PREFIX}{}", self.version)
    }
}

fn parse_version(name: &str) -> Option<u32> {
    name.strip_prefix(NAME_PREFIX)?.parse().ok()
}

impl OpenSearch {
    pub(in crate::articles::search) fn current_structure(&self) -> String {
        CURRENT_STRUCTURE.name()
    }

    pub(in crate::articles::search) fn supports(&self, structure: &str) -> bool {
        IndexStructure::find(structure).is_some()
    }

    pub(in crate::articles::search) fn is_newer(&self, structure: &str) -> bool {
        parse_version(structure).is_some_and(|version| version > CURRENT_STRUCTURE.version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_current_and_previous_structures() {
        assert_eq!(
            IndexStructure::find(&CURRENT_STRUCTURE.name()),
            Some(CURRENT_STRUCTURE)
        );
        assert!(!IndexStructure::find("opensearch-1").unwrap().has_languages);
        for unknown in ["opensearch-0", "opensearch-999", "opensearch-", "other-2"] {
            assert_eq!(IndexStructure::find(unknown), None, "{unknown}");
        }
    }
}

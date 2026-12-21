// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, BTreeSet};

use uuid::Uuid;

use crate::document::Id;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IdMapping {
    pairs: BTreeMap<Id, Id>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MappingError {
    #[error("identifier {0} is mapped more than once")]
    DuplicateRetired(Id),
    #[error("identifier {0} is the replacement of more than one identifier")]
    DuplicateFresh(Id),
    #[error("identifier {0} is both retired and a replacement")]
    FreshIsRetired(Id),
}

impl IdMapping {
    pub fn fresh_for(retired: impl IntoIterator<Item = Id>) -> Self {
        let retired: BTreeSet<Id> = retired.into_iter().collect();
        let mut used = BTreeSet::new();
        let pairs = retired
            .iter()
            .map(|&old| {
                let fresh = loop {
                    let candidate = Id::from(Uuid::now_v7());
                    if !retired.contains(&candidate) && used.insert(candidate) {
                        break candidate;
                    }
                };
                (old, fresh)
            })
            .collect();
        Self { pairs }
    }

    pub fn from_pairs(pairs: impl IntoIterator<Item = (Id, Id)>) -> Result<Self, MappingError> {
        let mut mapping = BTreeMap::new();
        let mut fresh_ids = BTreeSet::new();
        for (retired, fresh) in pairs {
            if mapping.insert(retired, fresh).is_some() {
                return Err(MappingError::DuplicateRetired(retired));
            }
            if !fresh_ids.insert(fresh) {
                return Err(MappingError::DuplicateFresh(fresh));
            }
        }
        if let Some(&clash) = fresh_ids.iter().find(|fresh| mapping.contains_key(fresh)) {
            return Err(MappingError::FreshIsRetired(clash));
        }
        Ok(Self { pairs: mapping })
    }

    pub fn extended_for(&self, retired: impl IntoIterator<Item = Id>) -> Self {
        let replacements: BTreeSet<Id> = self.pairs.values().copied().collect();
        let missing = retired
            .into_iter()
            .filter(|id| !self.pairs.contains_key(id) && !replacements.contains(id));
        let mut pairs = Self::fresh_for(missing).pairs;
        pairs.extend(self.pairs());
        Self { pairs }
    }

    pub fn get(&self, retired: Id) -> Option<Id> {
        self.pairs.get(&retired).copied()
    }

    pub fn len(&self) -> usize {
        self.pairs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    pub fn pairs(&self) -> impl Iterator<Item = (Id, Id)> + '_ {
        self.pairs.iter().map(|(&retired, &fresh)| (retired, fresh))
    }
}

pub(super) fn fresh_id() -> Id {
    Id::from(Uuid::now_v7())
}

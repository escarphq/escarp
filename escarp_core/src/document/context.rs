// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, HashSet};

use super::{DocumentError, ErrorCode, Id, Source, fields::Object, limits::MAX_CONTENT_ITEMS};

pub(super) struct Context<'a> {
    ids: HashSet<Id>,
    content_items: usize,
    sources: &'a BTreeMap<Id, Source>,
}

impl<'a> Context<'a> {
    pub(super) fn new(sources: &'a BTreeMap<Id, Source>) -> Self {
        Self {
            ids: sources.keys().copied().collect(),
            content_items: 0,
            sources,
        }
    }

    pub(super) fn register_id(&mut self, id: Id) -> Result<(), DocumentError> {
        if self.ids.insert(id) {
            return Ok(());
        }
        Err(DocumentError::new(
            ErrorCode::DuplicateId,
            Some(id),
            format!("identifier {id} is used more than once"),
        ))
    }

    pub(super) fn take_element_id(&mut self, object: &mut Object) -> Result<Id, DocumentError> {
        let id = object.id("id")?;
        self.register_id(id)?;
        object.set_location(id);
        Ok(id)
    }

    pub(super) fn count_content_items(
        &mut self,
        count: usize,
        location: Id,
    ) -> Result<(), DocumentError> {
        self.content_items += count;
        if self.content_items > MAX_CONTENT_ITEMS {
            return Err(DocumentError::new(
                ErrorCode::LimitExceeded,
                Some(location),
                format!(
                    "a document must not contain more than {MAX_CONTENT_ITEMS} blocks, list items and fact entries"
                ),
            ));
        }
        Ok(())
    }

    pub(super) fn ensure_source(&self, source: Id, location: Id) -> Result<(), DocumentError> {
        if self.sources.contains_key(&source) {
            return Ok(());
        }
        Err(DocumentError::new(
            ErrorCode::UnknownSource,
            Some(location),
            format!("source {source} does not exist"),
        ))
    }
}

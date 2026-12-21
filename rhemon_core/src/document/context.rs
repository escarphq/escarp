// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, HashSet};

use super::{
    DocumentError, ErrorCode, Id, Source,
    diagnostics::{DeferredDiagnostic, Diagnostic, ValidationLevel},
    fields::Object,
    limits::{MAX_CONTENT_ITEMS, MAX_DOCUMENT_PATH_POINTS},
};

pub(super) struct Context<'a> {
    ids: HashSet<Id>,
    content_items: usize,
    path_points: usize,
    sources: &'a BTreeMap<Id, Source>,
    level: ValidationLevel,
    node: Option<Id>,
    reported: HashSet<Diagnostic>,
    diagnostics: Vec<DeferredDiagnostic>,
}

impl<'a> Context<'a> {
    pub(super) fn new(sources: &'a BTreeMap<Id, Source>, level: ValidationLevel) -> Self {
        Self {
            ids: sources.keys().copied().collect(),
            content_items: 0,
            path_points: 0,
            sources,
            level,
            node: None,
            reported: HashSet::new(),
            diagnostics: Vec::new(),
        }
    }

    pub(super) fn enter_node(&mut self, node: Id) {
        self.node = Some(node);
    }

    pub(super) fn into_diagnostics(self) -> Vec<DeferredDiagnostic> {
        self.diagnostics
    }

    pub(super) fn defer_in_draft(&mut self, error: DocumentError) -> Result<(), DocumentError> {
        let (ValidationLevel::Draft, Some(node)) = (self.level, self.node) else {
            return Err(error);
        };
        let diagnostic = Diagnostic {
            code: error.code(),
            location: error.location(),
        };
        if self.reported.insert(diagnostic) {
            self.diagnostics
                .push(DeferredDiagnostic { node, diagnostic });
        }
        Ok(())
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
                    "a document must not contain more than {MAX_CONTENT_ITEMS} content items such as blocks, list items, fact entries, table columns, table cells and chart values"
                ),
            ));
        }
        Ok(())
    }

    pub(super) fn count_path_points(
        &mut self,
        count: usize,
        location: Id,
    ) -> Result<(), DocumentError> {
        self.path_points += count;
        if self.path_points > MAX_DOCUMENT_PATH_POINTS {
            return Err(DocumentError::new(
                ErrorCode::LimitExceeded,
                Some(location),
                format!(
                    "a document must not contain more than {MAX_DOCUMENT_PATH_POINTS} path points"
                ),
            ));
        }
        Ok(())
    }

    pub(super) fn ensure_source(&mut self, source: Id, location: Id) -> Result<(), DocumentError> {
        if self.sources.contains_key(&source) {
            return Ok(());
        }
        self.defer_in_draft(DocumentError::new(
            ErrorCode::UnknownSource,
            Some(location),
            format!("source {source} does not exist"),
        ))
    }
}

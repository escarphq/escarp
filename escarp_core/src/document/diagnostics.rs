// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashMap;

use super::{Document, ErrorCode, Id, limits::MAX_DIAGNOSTICS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValidationLevel {
    Publication,
    Draft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Diagnostic {
    pub code: ErrorCode,
    pub location: Option<Id>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedDocument {
    pub document: Document,
    pub diagnostics: Vec<Diagnostic>,
    pub diagnostics_truncated: bool,
}

pub(super) struct DeferredDiagnostic {
    pub(super) node: Id,
    pub(super) diagnostic: Diagnostic,
}

impl ValidatedDocument {
    pub(super) fn new(document: Document, deferred: Vec<DeferredDiagnostic>) -> Self {
        let positions: HashMap<Id, usize> = document
            .reading_order()
            .enumerate()
            .map(|(position, (id, _))| (id, position))
            .collect();
        let mut deferred = deferred;
        deferred.sort_by_key(|entry| {
            (
                positions.get(&entry.node).copied().unwrap_or(usize::MAX),
                entry.node,
                entry.diagnostic.code.as_str(),
            )
        });
        let diagnostics_truncated = deferred.len() > MAX_DIAGNOSTICS;
        let diagnostics = deferred
            .into_iter()
            .take(MAX_DIAGNOSTICS)
            .map(|entry| entry.diagnostic)
            .collect();
        Self {
            document,
            diagnostics,
            diagnostics_truncated,
        }
    }
}

// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;

use super::mapping::fresh_id;
use crate::document::{Document, DocumentError, DocumentKind, ValidationLevel};

pub fn redaction_fallback_document(kind: DocumentKind) -> Result<Document, DocumentError> {
    let root = fresh_id();
    let heading = fresh_id();
    let removed = fresh_id();
    let value = json!({
        "schema": 1,
        "root": root,
        "nodes": {
            root.to_string(): {
                "type": kind.root_type(),
                "children": [heading, removed]
            },
            heading.to_string(): {
                "type": "heading",
                "content": [{ "type": "redaction" }]
            },
            removed.to_string(): { "type": "redacted" }
        },
        "sources": {}
    });
    Document::from_value_with(value, kind, ValidationLevel::Publication)
        .map(|validated| validated.document)
}

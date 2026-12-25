// SPDX-License-Identifier: AGPL-3.0-only

mod apply;
mod draft;
mod elements;
mod fallback;
mod index;
mod mapping;
mod names;
mod plan;
mod presentation;
mod redact;
mod remap;
mod root;
mod root_entries;

pub use draft::{DraftRewrite, DraftRewriteContext, DraftStep, rewrite_draft};
pub use fallback::redaction_fallback_document;
pub use index::RetirementIndex;
pub use mapping::{IdMapping, MappingError};
pub use plan::{RedactionPlan, RedactionTargets};
pub use presentation::{ClearedField, ClearedPresentation};
pub use redact::{RedactError, redact, redact_draft, redact_with_cleared};
pub use remap::remap_ids;

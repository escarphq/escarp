// SPDX-License-Identifier: AGPL-3.0-only

mod block;
mod canonical;
mod canvas;
mod color;
mod comparison;
mod context;
mod diagnostics;
mod error;
mod fields;
mod id;
mod inline;
mod kind;
mod layout;
pub mod limits;
mod node;
mod path;
mod reading;
mod redaction;
mod source;
mod structure;
mod unknown;

pub use block::{Block, BlockKind, ListItem};
pub use canonical::{CURRENT_SCHEMA_VERSION, Document};
pub use canvas::CanvasKey;
pub use comparison::{
    Aspect, Change, ChangeAction, ChangeId, ChangeIdError, ChangeOutcome, ChangeTarget, Comparison,
    ComparisonLimits, ConflictReason, Revert, RevertStatus, SectionReference, SegmentContent,
    TextOperation, TextSegment, UnknownChange, compare_documents, revert_changes,
};
pub use diagnostics::{Diagnostic, ValidatedDocument, ValidationLevel};
pub use error::{DocumentError, ErrorCode};
pub use id::Id;
pub use inline::{Inline, InlineKind, Mark, MarkKind};
pub use kind::DocumentKind;
pub use layout::{AutoAlign, AutoDirection, Breakpoint, Frame, Layout, LayoutKind};
pub use node::{FactEntry, Node, NodeKind, ShapeKind};
pub use path::{Path, PathHandle, PathPoint, Stroke};
pub use reading::{PassageRole, ReadingOrder, TextPassage};
pub use redaction::{
    DraftRewrite, DraftRewriteContext, DraftStep, IdMapping, MappingError, RedactError,
    RedactionPlan, RedactionTargets, RetirementIndex, redact, redact_draft,
    redaction_fallback_document, remap_ids, rewrite_draft,
};
pub use source::Source;

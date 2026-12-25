// SPDX-License-Identifier: AGPL-3.0-only

mod block;
mod canonical;
mod canvas;
mod chart;
mod color;
mod comparison;
mod connector;
mod content;
mod context;
mod diagnostics;
mod error;
mod fields;
mod figure;
mod formula;
mod gradient;
mod id;
mod inline;
mod kind;
mod layout;
pub mod limits;
mod node;
mod number;
mod palette;
mod path;
mod reading;
mod redaction;
mod root_entries;
mod source;
mod structure;
mod style;
mod style_presets;
mod table;
mod unknown;

pub use block::{Block, BlockKind, ListItem};
pub use canonical::{CURRENT_SCHEMA_VERSION, Document};
pub use canvas::CanvasKey;
pub use chart::{CategoryAxis, Chart, ChartKind, ChartSeries, LegendPosition, ValueAxis};
pub use comparison::{
    Aspect, Change, ChangeAction, ChangeId, ChangeIdError, ChangeOutcome, ChangeTarget, Comparison,
    ComparisonLimits, ConflictReason, Revert, RevertStatus, SectionReference, SegmentContent,
    TextOperation, TextSegment, UnknownChange, compare_documents, revert_changes,
};
pub use connector::{
    Connector, ConnectorEnd, ConnectorMarker, ConnectorRoute, ConnectorSide, ConnectorStroke,
};
pub use diagnostics::{Diagnostic, ValidatedDocument, ValidationLevel};
pub use error::{DocumentError, ErrorCode};
pub use figure::{Crop, FigureFit};
pub use formula::Formula;
pub use gradient::{Gradient, GradientKind, GradientStop};
pub use id::Id;
pub use inline::{Inline, InlineKind, Mark, MarkKind};
pub use kind::DocumentKind;
pub use layout::{AutoAlign, AutoDirection, Breakpoint, ColumnGrid, Frame, Layout, LayoutKind};
pub use node::{FactEntry, Node, NodeKind, ShapeKind};
pub use palette::Swatch;
pub use path::{Path, PathHandle, PathPoint, Stroke};
pub use reading::{PassageRole, ReadingOrder, TextPassage};
pub use redaction::{
    ClearedField, ClearedPresentation, DraftRewrite, DraftRewriteContext, DraftStep, IdMapping,
    MappingError, RedactError, RedactionPlan, RedactionTargets, RetirementIndex, redact,
    redact_draft, redact_with_cleared, redaction_fallback_document, remap_ids, rewrite_draft,
};
pub use source::Source;
pub use style::{
    Background, BackgroundFit, BackgroundImage, Border, Font, LineStyle, Shadow, Style, TextAlign,
    Typography,
};
pub use style_presets::StylePreset;
pub use table::{
    CellAlign, CellLook, CellVerticalAlign, LineVisibility, Table, TableCell, TableColumn,
    TableLines, TableRow,
};

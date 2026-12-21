// SPDX-License-Identifier: AGPL-3.0-only

use super::Id;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    InvalidDocument,
    InvalidSchemaVersion,
    UnsupportedSchemaVersion,
    InvalidId,
    DuplicateId,
    MissingNode,
    OrphanNode,
    MultipleParents,
    Cycle,
    InvalidRoot,
    HeadingRequired,
    MisplacedHeading,
    SectionTooDeep,
    TreeTooDeep,
    InvalidChildren,
    InvalidNode,
    InvalidFrame,
    MissingFrame,
    FrameWithoutLayout,
    InvalidLayout,
    CanvasTooTall,
    InvalidText,
    InvalidMark,
    InvalidLink,
    InvalidCitation,
    UnknownSource,
    InvalidSource,
    InvalidFigure,
    InvalidShape,
    InvalidPath,
    InvalidStyle,
    InvalidTable,
    InvalidChart,
    InvalidFormula,
    InvalidConnector,
    LimitExceeded,
    UnknownContent,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidDocument => "invalid_document",
            Self::InvalidSchemaVersion => "invalid_schema_version",
            Self::UnsupportedSchemaVersion => "unsupported_schema_version",
            Self::InvalidId => "invalid_id",
            Self::DuplicateId => "duplicate_id",
            Self::MissingNode => "missing_node",
            Self::OrphanNode => "orphan_node",
            Self::MultipleParents => "multiple_parents",
            Self::Cycle => "cycle",
            Self::InvalidRoot => "invalid_root",
            Self::HeadingRequired => "heading_required",
            Self::MisplacedHeading => "misplaced_heading",
            Self::SectionTooDeep => "section_too_deep",
            Self::TreeTooDeep => "tree_too_deep",
            Self::InvalidChildren => "invalid_children",
            Self::InvalidNode => "invalid_node",
            Self::InvalidFrame => "invalid_frame",
            Self::MissingFrame => "missing_frame",
            Self::FrameWithoutLayout => "frame_without_layout",
            Self::InvalidLayout => "invalid_layout",
            Self::CanvasTooTall => "canvas_too_tall",
            Self::InvalidText => "invalid_text",
            Self::InvalidMark => "invalid_mark",
            Self::InvalidLink => "invalid_link",
            Self::InvalidCitation => "invalid_citation",
            Self::UnknownSource => "unknown_source",
            Self::InvalidSource => "invalid_source",
            Self::InvalidFigure => "invalid_figure",
            Self::InvalidShape => "invalid_shape",
            Self::InvalidPath => "invalid_path",
            Self::InvalidStyle => "invalid_style",
            Self::InvalidTable => "invalid_table",
            Self::InvalidChart => "invalid_chart",
            Self::InvalidFormula => "invalid_formula",
            Self::InvalidConnector => "invalid_connector",
            Self::LimitExceeded => "limit_exceeded",
            Self::UnknownContent => "unknown_content",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct DocumentError {
    code: ErrorCode,
    location: Option<Id>,
    message: String,
}

impl DocumentError {
    pub(super) fn new(code: ErrorCode, location: Option<Id>, message: impl Into<String>) -> Self {
        Self {
            code,
            location,
            message: message.into(),
        }
    }

    pub fn code(&self) -> ErrorCode {
        self.code
    }

    pub fn location(&self) -> Option<Id> {
        self.location
    }
}

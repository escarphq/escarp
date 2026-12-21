// SPDX-License-Identifier: AGPL-3.0-only

use serde::ser::SerializeMap;

use super::{
    DocumentError, ErrorCode, Id, Inline,
    context::Context,
    fields::{Object, parse_optional_alt, validate_multiline_text},
    inline::parse_caption,
    limits::MAX_FORMULA_LENGTH,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Formula {
    pub tex: String,
    pub alt: String,
    pub caption: Option<Vec<Inline>>,
}

impl Formula {
    pub(super) fn serialize_into<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        map.serialize_entry("tex", &self.tex)?;
        if !self.alt.is_empty() {
            map.serialize_entry("alt", &self.alt)?;
        }
        if let Some(caption) = &self.caption {
            map.serialize_entry("caption", caption)?;
        }
        Ok(())
    }
}

pub(super) fn parse_formula(
    object: &mut Object,
    node: Id,
    context: &mut Context,
) -> Result<Formula, DocumentError> {
    object.set_code(ErrorCode::InvalidFormula);
    let tex = object.string("tex")?;
    if tex.trim().is_empty() {
        context.defer_in_draft(object.error("formulas must not be blank"))?;
    }
    validate_multiline_text(&tex, MAX_FORMULA_LENGTH, object)?;
    Ok(Formula {
        tex,
        alt: parse_optional_alt(object)?,
        caption: parse_caption(object, node, context)?,
    })
}

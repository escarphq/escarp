// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    DocumentError, ErrorCode, Id, NodeKind,
    context::Context,
    fields::{Object, validate_text},
    inline::parse_content,
    limits::{CROP_ROUNDING_TOLERANCE, CROP_SIZE_RANGE, MAX_ALT_LENGTH, SHARE_RANGE},
    number::serialize_number,
};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Crop {
    #[serde(serialize_with = "serialize_number")]
    pub x: f64,
    #[serde(serialize_with = "serialize_number")]
    pub y: f64,
    #[serde(serialize_with = "serialize_number")]
    pub width: f64,
    #[serde(serialize_with = "serialize_number")]
    pub height: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FigureFit {
    Contain,
}

impl Crop {
    fn is_full_image(&self) -> bool {
        self.x == 0.0
            && self.y == 0.0
            && self.width == 1.0
            && self.height == 1.0
            && self.extra.is_empty()
    }
}

pub(super) fn parse_figure(
    object: &mut Object,
    id: Id,
    context: &mut Context,
) -> Result<NodeKind, DocumentError> {
    object.set_code(ErrorCode::InvalidFigure);
    let media = object.id("media")?;
    let decorative = object.optional_bool("decorative")?.unwrap_or(false);
    let alt = object.optional_string("alt")?.unwrap_or_default();
    if decorative && !alt.is_empty() {
        return Err(object.error("decorative figures must not have alternative text"));
    }
    if !decorative && alt.trim().is_empty() {
        context.defer_in_draft(
            object.error("figures need alternative text unless they are decorative"),
        )?;
    }
    validate_text(&alt, MAX_ALT_LENGTH, object)?;
    let crop = object
        .nested("crop")?
        .map(parse_crop)
        .transpose()?
        .filter(|crop| !crop.is_full_image());
    let fit = object.optional_choice("fit", &[("contain", FigureFit::Contain)])?;
    let caption = object
        .optional_array("caption")?
        .map(|caption| parse_content(caption, id, context))
        .transpose()?;
    Ok(NodeKind::Figure {
        media,
        alt,
        decorative,
        crop,
        fit,
        caption,
    })
}

fn parse_crop(mut object: Object) -> Result<Crop, DocumentError> {
    let x = object.number_in("x", &SHARE_RANGE)?;
    let y = object.number_in("y", &SHARE_RANGE)?;
    let width = object.number_in("width", &CROP_SIZE_RANGE)?;
    let height = object.number_in("height", &CROP_SIZE_RANGE)?;
    let edge = 1.0 + CROP_ROUNDING_TOLERANCE;
    if x + width > edge || y + height > edge {
        return Err(object.error("crops must not reach beyond the image"));
    }
    Ok(Crop {
        x,
        y,
        width,
        height,
        extra: object.into_fields(),
    })
}

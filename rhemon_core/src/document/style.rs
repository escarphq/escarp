// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    DocumentError, ErrorCode, Id, NodeKind, ShapeKind,
    color::{parse_color, parse_optional_color},
    fields::Object,
    gradient::{Gradient, parse_gradient},
    limits::{
        BACKGROUND_SCALE_RANGE, FONT_SIZE_RANGE, FONT_WEIGHT_RANGE, FONT_WEIGHT_STEP,
        LETTER_SPACING_RANGE, LINE_HEIGHT_RANGE, MAX_BORDER_WIDTH, MAX_SHADOWS, PADDING_RANGE,
        PARAGRAPH_SPACING_RANGE, RADIUS_RANGE, SHADOW_BLUR_RANGE, SHADOW_OFFSET_RANGE, SHARE_RANGE,
    },
    number::{is_zero, serialize_number, serialize_optional_number},
};

const DEFAULT_BACKGROUND_FOCUS: f64 = 0.5;
const DEFAULT_BACKGROUND_SCALE: f64 = 1.0;
const DEFAULT_BACKGROUND_OPACITY: f64 = 1.0;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Style {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typography: Option<Typography>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<Background>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Border>,
    #[serde(serialize_with = "serialize_number", skip_serializing_if = "is_zero")]
    pub radius: f64,
    #[serde(serialize_with = "serialize_number", skip_serializing_if = "is_zero")]
    pub padding: f64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shadows: Vec<Shadow>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Typography {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<Font>,
    #[serde(
        serialize_with = "serialize_optional_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<u32>,
    #[serde(
        serialize_with = "serialize_optional_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub line_height: Option<f64>,
    #[serde(
        serialize_with = "serialize_optional_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub letter_spacing: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<TextAlign>,
    #[serde(
        serialize_with = "serialize_optional_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub paragraph_spacing: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Background {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gradient: Option<Gradient>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<BackgroundImage>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BackgroundImage {
    pub media: Id,
    pub fit: BackgroundFit,
    #[serde(
        serialize_with = "serialize_number",
        skip_serializing_if = "is_default_focus"
    )]
    pub x: f64,
    #[serde(
        serialize_with = "serialize_number",
        skip_serializing_if = "is_default_focus"
    )]
    pub y: f64,
    #[serde(
        serialize_with = "serialize_number",
        skip_serializing_if = "is_default_scale"
    )]
    pub scale: f64,
    #[serde(
        serialize_with = "serialize_number",
        skip_serializing_if = "is_default_opacity"
    )]
    pub opacity: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Border {
    pub color: String,
    #[serde(serialize_with = "serialize_number")]
    pub width: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<LineStyle>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shadow {
    #[serde(serialize_with = "serialize_number")]
    pub x: f64,
    #[serde(serialize_with = "serialize_number")]
    pub y: f64,
    #[serde(serialize_with = "serialize_number")]
    pub blur: f64,
    #[serde(serialize_with = "serialize_number", skip_serializing_if = "is_zero")]
    pub spread: f64,
    pub color: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Font {
    Sans,
    Reading,
    Serif,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    Start,
    Center,
    End,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BackgroundFit {
    Cover,
    Contain,
    Tile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LineStyle {
    Dashed,
    Dotted,
}

struct StyleRules {
    typography: bool,
    background: bool,
    background_color: bool,
    background_image: bool,
    border: bool,
    radius: bool,
    padding: bool,
    shadows: bool,
}

const FULL_STYLE: StyleRules = StyleRules {
    typography: true,
    background: true,
    background_color: true,
    background_image: true,
    border: true,
    radius: true,
    padding: true,
    shadows: true,
};

const PRESET_STYLE: StyleRules = StyleRules {
    background_image: false,
    ..FULL_STYLE
};

const ROOT_STYLE: StyleRules = StyleRules {
    typography: false,
    border: false,
    radius: false,
    padding: false,
    shadows: false,
    ..FULL_STYLE
};

const GROUP_STYLE: StyleRules = StyleRules {
    typography: false,
    padding: false,
    ..FULL_STYLE
};

const CHART_STYLE: StyleRules = StyleRules {
    typography: false,
    ..FULL_STYLE
};

const FIGURE_STYLE: StyleRules = StyleRules {
    background: false,
    ..GROUP_STYLE
};

const RECTANGLE_STYLE: StyleRules = StyleRules {
    background_color: false,
    ..GROUP_STYLE
};

const SHAPE_STYLE: StyleRules = StyleRules {
    radius: false,
    ..RECTANGLE_STYLE
};

const PATH_STYLE: StyleRules = StyleRules {
    border: false,
    radius: false,
    ..FIGURE_STYLE
};

fn style_rules(kind: &NodeKind) -> Option<&'static StyleRules> {
    match kind {
        NodeKind::Article { .. } | NodeKind::Profile { .. } => Some(&ROOT_STYLE),
        NodeKind::Group { .. } => Some(&GROUP_STYLE),
        NodeKind::Heading { .. }
        | NodeKind::Text { .. }
        | NodeKind::Facts { .. }
        | NodeKind::Table(_)
        | NodeKind::Formula(_) => Some(&FULL_STYLE),
        NodeKind::Chart(_) => Some(&CHART_STYLE),
        NodeKind::Figure { .. } => Some(&FIGURE_STYLE),
        NodeKind::Shape {
            shape: ShapeKind::Rectangle,
            ..
        } => Some(&RECTANGLE_STYLE),
        NodeKind::Shape { .. } => Some(&SHAPE_STYLE),
        NodeKind::Path(_) => Some(&PATH_STYLE),
        NodeKind::Section { .. }
        | NodeKind::Connector(_)
        | NodeKind::Redacted
        | NodeKind::Unknown { .. } => None,
    }
}

pub(super) fn accepts_style(kind: &NodeKind) -> bool {
    style_rules(kind).is_some()
}

pub(super) fn parse_style(
    value: Value,
    node: Id,
    kind: &NodeKind,
) -> Result<Option<Box<Style>>, DocumentError> {
    let object = Object::from_value(value, ErrorCode::InvalidStyle, Some(node), "a style")?;
    let Some(rules) = style_rules(kind) else {
        return Err(object.error(format!("{} nodes cannot have a style", kind.type_name())));
    };
    let style = parse_style_object(object, rules, kind.type_name())?;
    Ok(omit_default(style).map(Box::new))
}

pub(super) fn parse_preset_style(object: Object) -> Result<Style, DocumentError> {
    parse_style_object(object, &PRESET_STYLE, "preset")
}

fn parse_style_object(
    mut object: Object,
    rules: &StyleRules,
    owner: &str,
) -> Result<Style, DocumentError> {
    for (key, is_allowed) in [
        ("typography", rules.typography),
        ("background", rules.background),
        ("border", rules.border),
        ("radius", rules.radius),
        ("padding", rules.padding),
        ("shadows", rules.shadows),
    ] {
        if !is_allowed && object.contains(key) {
            return Err(object.error(format!("the style of this {owner} cannot have `{key}`")));
        }
    }
    Ok(Style {
        typography: object
            .nested("typography")?
            .map(parse_typography)
            .transpose()?
            .and_then(omit_default),
        background: object
            .nested("background")?
            .map(|background| parse_background(background, rules))
            .transpose()?
            .and_then(omit_default),
        border: object.nested("border")?.map(parse_border).transpose()?,
        radius: object
            .optional_number_in("radius", &RADIUS_RANGE)?
            .unwrap_or(0.0),
        padding: object
            .optional_number_in("padding", &PADDING_RANGE)?
            .unwrap_or(0.0),
        shadows: parse_shadows(&mut object)?,
        extra: object.into_fields(),
    })
}

pub(super) fn parse_line_style(object: &mut Object) -> Result<Option<LineStyle>, DocumentError> {
    object.optional_choice(
        "line",
        &[("dashed", LineStyle::Dashed), ("dotted", LineStyle::Dotted)],
    )
}

pub(super) fn remove_background_image(style: &mut Option<Box<Style>>, media: Id) -> bool {
    let Some(mut changed) = style.take() else {
        return false;
    };
    let is_removed = changed.background.as_mut().is_some_and(|background| {
        background
            .image
            .take_if(|image| image.media == media)
            .is_some()
    });
    changed.background = changed.background.take().and_then(omit_default);
    *style = omit_default(*changed).map(Box::new);
    is_removed
}

fn omit_default<T: Default + PartialEq>(value: T) -> Option<T> {
    (value != T::default()).then_some(value)
}

fn parse_typography(mut object: Object) -> Result<Typography, DocumentError> {
    let weight = object.optional_integer_in("weight", &FONT_WEIGHT_RANGE)?;
    if weight.is_some_and(|weight| !weight.is_multiple_of(FONT_WEIGHT_STEP)) {
        return Err(object.error(format!("`weight` must be a multiple of {FONT_WEIGHT_STEP}")));
    }
    Ok(Typography {
        font: object.optional_choice(
            "font",
            &[
                ("sans", Font::Sans),
                ("reading", Font::Reading),
                ("serif", Font::Serif),
                ("mono", Font::Mono),
            ],
        )?,
        size: object.optional_number_in("size", &FONT_SIZE_RANGE)?,
        weight,
        line_height: object.optional_number_in("lineHeight", &LINE_HEIGHT_RANGE)?,
        letter_spacing: object.optional_number_in("letterSpacing", &LETTER_SPACING_RANGE)?,
        align: object.optional_choice(
            "align",
            &[
                ("start", TextAlign::Start),
                ("center", TextAlign::Center),
                ("end", TextAlign::End),
                ("justify", TextAlign::Justify),
            ],
        )?,
        paragraph_spacing: object
            .optional_number_in("paragraphSpacing", &PARAGRAPH_SPACING_RANGE)?,
        color: parse_optional_color(&mut object, "color")?,
        extra: object.into_fields(),
    })
}

fn parse_background(mut object: Object, rules: &StyleRules) -> Result<Background, DocumentError> {
    if !rules.background_color && object.contains("color") {
        return Err(object.error("shapes use `fill` instead of a background color"));
    }
    if !rules.background_image && object.contains("image") {
        return Err(object.error("style presets cannot have a background image"));
    }
    Ok(Background {
        color: parse_optional_color(&mut object, "color")?,
        gradient: object.nested("gradient")?.map(parse_gradient).transpose()?,
        image: object
            .nested("image")?
            .map(parse_background_image)
            .transpose()?,
        extra: object.into_fields(),
    })
}

fn parse_background_image(mut object: Object) -> Result<BackgroundImage, DocumentError> {
    Ok(BackgroundImage {
        media: object.id("media")?,
        fit: object.choice(
            "fit",
            &[
                ("cover", BackgroundFit::Cover),
                ("contain", BackgroundFit::Contain),
                ("tile", BackgroundFit::Tile),
            ],
        )?,
        x: object
            .optional_number_in("x", &SHARE_RANGE)?
            .unwrap_or(DEFAULT_BACKGROUND_FOCUS),
        y: object
            .optional_number_in("y", &SHARE_RANGE)?
            .unwrap_or(DEFAULT_BACKGROUND_FOCUS),
        scale: object
            .optional_number_in("scale", &BACKGROUND_SCALE_RANGE)?
            .unwrap_or(DEFAULT_BACKGROUND_SCALE),
        opacity: object
            .optional_number_in("opacity", &SHARE_RANGE)?
            .unwrap_or(DEFAULT_BACKGROUND_OPACITY),
        extra: object.into_fields(),
    })
}

fn parse_border(mut object: Object) -> Result<Border, DocumentError> {
    Ok(Border {
        color: parse_color(&mut object, "color")?,
        width: object.positive_number("width", MAX_BORDER_WIDTH)?,
        line: parse_line_style(&mut object)?,
        extra: object.into_fields(),
    })
}

fn parse_shadows(object: &mut Object) -> Result<Vec<Shadow>, DocumentError> {
    let values = object.optional_array("shadows")?.unwrap_or_default();
    object.ensure_max_entries("shadows", values.len(), MAX_SHADOWS)?;
    values
        .into_iter()
        .map(|value| parse_shadow(object.entry(value, "a shadow")?))
        .collect()
}

fn parse_shadow(mut object: Object) -> Result<Shadow, DocumentError> {
    Ok(Shadow {
        x: object.number_in("x", &SHADOW_OFFSET_RANGE)?,
        y: object.number_in("y", &SHADOW_OFFSET_RANGE)?,
        blur: object.number_in("blur", &SHADOW_BLUR_RANGE)?,
        spread: object
            .optional_number_in("spread", &SHADOW_OFFSET_RANGE)?
            .unwrap_or(0.0),
        color: parse_color(&mut object, "color")?,
        extra: object.into_fields(),
    })
}

fn is_default_focus(value: &f64) -> bool {
    *value == DEFAULT_BACKGROUND_FOCUS
}

fn is_default_scale(value: &f64) -> bool {
    *value == DEFAULT_BACKGROUND_SCALE
}

fn is_default_opacity(value: &f64) -> bool {
    *value == DEFAULT_BACKGROUND_OPACITY
}

// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeMap;

use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value};

use super::{
    Block, Breakpoint, Chart, Connector, Crop, DocumentError, DocumentKind, ErrorCode, FigureFit,
    Formula, Frame, Id, Inline, Layout, Path, Style, StylePreset, Swatch, Table,
    block::parse_blocks,
    chart::parse_chart,
    color::is_color,
    connector::parse_connector,
    context::Context,
    fields::{Object, serialize_fields, validate_name},
    figure::parse_figure,
    formula::parse_formula,
    inline::{has_visible_text, parse_content},
    layout::{GROUP_LAYOUTS, LayoutRules, ROOT_LAYOUTS, parse_frames, parse_layouts},
    limits::{MAX_NODE_NAME_LENGTH, MAX_NODES},
    palette::parse_palette,
    path::parse_path,
    root_entries::reject_root_entries,
    style::parse_style,
    style_presets::{
        STYLE_PRESET_FIELD, STYLE_PRESETS_FIELD, parse_style_preset_hint, parse_style_presets,
    },
    table::parse_table,
};

const NAME_FIELD: &str = "name";
const LOCKED_FIELD: &str = "locked";

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub kind: NodeKind,
    pub frames: BTreeMap<Breakpoint, Frame>,
    pub style: Option<Box<Style>>,
    pub style_preset: Option<Id>,
    pub name: Option<String>,
    pub locked: bool,
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NodeKind {
    Article {
        children: Vec<Id>,
        layouts: BTreeMap<Breakpoint, Layout>,
        palette: Vec<Swatch>,
        style_presets: Vec<StylePreset>,
    },
    Profile {
        children: Vec<Id>,
        layouts: BTreeMap<Breakpoint, Layout>,
        palette: Vec<Swatch>,
        style_presets: Vec<StylePreset>,
    },
    Section {
        children: Vec<Id>,
    },
    Group {
        children: Vec<Id>,
        layouts: BTreeMap<Breakpoint, Layout>,
    },
    Heading {
        content: Vec<Inline>,
    },
    Text {
        blocks: Vec<Block>,
    },
    Figure {
        media: Id,
        alt: String,
        decorative: bool,
        crop: Option<Crop>,
        fit: Option<FigureFit>,
        caption: Option<Vec<Inline>>,
    },
    Facts {
        entries: Vec<FactEntry>,
    },
    Table(Table),
    Chart(Chart),
    Formula(Formula),
    Shape {
        shape: ShapeKind,
        fill: String,
    },
    Path(Path),
    Connector(Connector),
    Redacted,
    Unknown {
        node_type: String,
        children: Option<Vec<Id>>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShapeKind {
    Rectangle,
    Ellipse,
    Triangle,
    RightTriangle,
    Diamond,
    Parallelogram,
    Trapezoid,
    Pentagon,
    Hexagon,
    Octagon,
    Star,
    Arrow,
    DoubleArrow,
    Chevron,
    Cross,
    SpeechBubble,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FactEntry {
    pub id: Id,
    pub label: Vec<Inline>,
    pub value: Vec<Inline>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Node {
    pub fn children(&self) -> &[Id] {
        match &self.kind {
            NodeKind::Article { children, .. }
            | NodeKind::Profile { children, .. }
            | NodeKind::Section { children }
            | NodeKind::Group { children, .. }
            | NodeKind::Unknown {
                children: Some(children),
                ..
            } => children,
            _ => &[],
        }
    }

    pub(super) fn children_mut(&mut self) -> Option<&mut Vec<Id>> {
        match &mut self.kind {
            NodeKind::Article { children, .. }
            | NodeKind::Profile { children, .. }
            | NodeKind::Section { children }
            | NodeKind::Group { children, .. } => Some(children),
            NodeKind::Unknown { children, .. } => children.as_mut(),
            _ => None,
        }
    }

    pub fn media_references(&self) -> Vec<Id> {
        let figure = match self.kind {
            NodeKind::Figure { media, .. } => Some(media),
            _ => None,
        };
        let background = self
            .style
            .as_ref()
            .and_then(|style| style.background.as_ref())
            .and_then(|background| background.image.as_ref())
            .map(|image| image.media);
        figure.into_iter().chain(background).collect()
    }
}

impl NodeKind {
    pub fn type_name(&self) -> &str {
        match self {
            Self::Article { .. } => "article",
            Self::Profile { .. } => "profile",
            Self::Section { .. } => "section",
            Self::Group { .. } => "group",
            Self::Heading { .. } => "heading",
            Self::Text { .. } => "text",
            Self::Figure { .. } => "figure",
            Self::Facts { .. } => "facts",
            Self::Table(_) => "table",
            Self::Chart(_) => "chart",
            Self::Formula(_) => "formula",
            Self::Shape { .. } => "shape",
            Self::Path(_) => "path",
            Self::Connector(_) => "connector",
            Self::Redacted => "redacted",
            Self::Unknown { node_type, .. } => node_type,
        }
    }

    pub fn is_placeable(&self) -> bool {
        matches!(
            self,
            Self::Group { .. }
                | Self::Heading { .. }
                | Self::Text { .. }
                | Self::Figure { .. }
                | Self::Facts { .. }
                | Self::Table(_)
                | Self::Chart(_)
                | Self::Formula(_)
                | Self::Shape { .. }
                | Self::Path(_)
                | Self::Redacted
        )
    }

    pub fn is_container(&self) -> bool {
        matches!(
            self,
            Self::Article { .. } | Self::Profile { .. } | Self::Section { .. } | Self::Group { .. }
        )
    }

    pub fn is_layout_container(&self) -> bool {
        matches!(
            self,
            Self::Article { .. } | Self::Profile { .. } | Self::Group { .. }
        )
    }

    pub fn layouts(&self) -> Option<&BTreeMap<Breakpoint, Layout>> {
        match self {
            Self::Article { layouts, .. }
            | Self::Profile { layouts, .. }
            | Self::Group { layouts, .. } => Some(layouts),
            _ => None,
        }
    }

    pub(super) fn layouts_mut(&mut self) -> Option<&mut BTreeMap<Breakpoint, Layout>> {
        match self {
            Self::Article { layouts, .. }
            | Self::Profile { layouts, .. }
            | Self::Group { layouts, .. } => Some(layouts),
            _ => None,
        }
    }

    pub fn palette(&self) -> &[Swatch] {
        match self {
            Self::Article { palette, .. } | Self::Profile { palette, .. } => palette,
            _ => &[],
        }
    }

    pub(super) fn palette_mut(&mut self) -> Option<&mut Vec<Swatch>> {
        match self {
            Self::Article { palette, .. } | Self::Profile { palette, .. } => Some(palette),
            _ => None,
        }
    }

    pub fn style_presets(&self) -> &[StylePreset] {
        match self {
            Self::Article { style_presets, .. } | Self::Profile { style_presets, .. } => {
                style_presets
            }
            _ => &[],
        }
    }

    pub(super) fn style_presets_mut(&mut self) -> Option<&mut Vec<StylePreset>> {
        match self {
            Self::Article { style_presets, .. } | Self::Profile { style_presets, .. } => {
                Some(style_presets)
            }
            _ => None,
        }
    }

    pub fn is_presentation(&self) -> bool {
        match self {
            Self::Shape { .. } => true,
            Self::Path(path) => path.alt.is_empty(),
            Self::Connector(connector) => connector.alt.is_empty(),
            _ => false,
        }
    }

    pub fn is_unknown(&self) -> bool {
        matches!(self, Self::Unknown { .. })
    }

    fn accepts_frames(&self) -> bool {
        self.is_placeable() || self.is_unknown()
    }
}

impl Serialize for Node {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("type", self.kind.type_name())?;
        match &self.kind {
            NodeKind::Article {
                children,
                layouts,
                palette,
                style_presets,
            }
            | NodeKind::Profile {
                children,
                layouts,
                palette,
                style_presets,
            } => {
                map.serialize_entry("children", children)?;
                if !layouts.is_empty() {
                    map.serialize_entry("layouts", layouts)?;
                }
                if !palette.is_empty() {
                    map.serialize_entry("palette", palette)?;
                }
                if !style_presets.is_empty() {
                    map.serialize_entry(STYLE_PRESETS_FIELD, style_presets)?;
                }
            }
            NodeKind::Group { children, layouts } => {
                map.serialize_entry("children", children)?;
                if !layouts.is_empty() {
                    map.serialize_entry("layouts", layouts)?;
                }
            }
            NodeKind::Section { children } => map.serialize_entry("children", children)?,
            NodeKind::Heading { content } => map.serialize_entry("content", content)?,
            NodeKind::Text { blocks } => map.serialize_entry("blocks", blocks)?,
            NodeKind::Figure {
                media,
                alt,
                decorative,
                crop,
                fit,
                caption,
            } => {
                map.serialize_entry("media", media)?;
                map.serialize_entry("alt", alt)?;
                if *decorative {
                    map.serialize_entry("decorative", decorative)?;
                }
                if let Some(crop) = crop {
                    map.serialize_entry("crop", crop)?;
                }
                if let Some(fit) = fit {
                    map.serialize_entry("fit", fit)?;
                }
                if let Some(caption) = caption {
                    map.serialize_entry("caption", caption)?;
                }
            }
            NodeKind::Facts { entries } => map.serialize_entry("entries", entries)?,
            NodeKind::Table(table) => table.serialize_into(&mut map)?,
            NodeKind::Chart(chart) => chart.serialize_into(&mut map)?,
            NodeKind::Formula(formula) => formula.serialize_into(&mut map)?,
            NodeKind::Shape { shape, fill } => {
                map.serialize_entry("shape", shape)?;
                map.serialize_entry("fill", fill)?;
            }
            NodeKind::Path(path) => path.serialize_into(&mut map)?,
            NodeKind::Connector(connector) => connector.serialize_into(&mut map)?,
            NodeKind::Redacted => {}
            NodeKind::Unknown { children, .. } => {
                if let Some(children) = children {
                    map.serialize_entry("children", children)?;
                }
            }
        }
        if !self.frames.is_empty() {
            map.serialize_entry("frames", &self.frames)?;
        }
        if let Some(style) = &self.style {
            map.serialize_entry("style", style)?;
        }
        if let Some(style_preset) = &self.style_preset {
            map.serialize_entry(STYLE_PRESET_FIELD, style_preset)?;
        }
        if let Some(name) = &self.name {
            map.serialize_entry(NAME_FIELD, name)?;
        }
        if self.locked {
            map.serialize_entry(LOCKED_FIELD, &self.locked)?;
        }
        serialize_fields(&mut map, &self.extra)?;
        map.end()
    }
}

pub(super) fn parse_node(
    id: Id,
    value: Value,
    context: &mut Context,
) -> Result<Node, DocumentError> {
    let mut object = Object::from_value(value, ErrorCode::InvalidNode, Some(id), "a node")?;
    let node_type = object.string("type")?;
    let kind = match node_type.as_str() {
        "article" => NodeKind::Article {
            children: parse_children(&mut object, id)?.unwrap_or_default(),
            layouts: parse_own_layouts(&mut object, id, &ROOT_LAYOUTS)?,
            palette: parse_palette(&mut object, id, context)?,
            style_presets: parse_style_presets(&mut object, id, context)?,
        },
        "profile" => NodeKind::Profile {
            children: parse_children(&mut object, id)?.unwrap_or_default(),
            layouts: parse_own_layouts(&mut object, id, &ROOT_LAYOUTS)?,
            palette: parse_palette(&mut object, id, context)?,
            style_presets: parse_style_presets(&mut object, id, context)?,
        },
        "section" => NodeKind::Section {
            children: parse_children(&mut object, id)?.unwrap_or_default(),
        },
        "group" => NodeKind::Group {
            children: parse_children(&mut object, id)?.unwrap_or_default(),
            layouts: parse_own_layouts(&mut object, id, &GROUP_LAYOUTS)?,
        },
        "heading" => parse_heading(&mut object, id, context)?,
        "text" => NodeKind::Text {
            blocks: parse_blocks(object.array("blocks")?, id, context)?,
        },
        "figure" => parse_figure(&mut object, id, context)?,
        "facts" => parse_facts(&mut object, id, context)?,
        "table" => NodeKind::Table(parse_table(&mut object, id, context)?),
        "chart" => NodeKind::Chart(parse_chart(&mut object, id, context)?),
        "formula" => NodeKind::Formula(parse_formula(&mut object, id, context)?),
        "shape" => parse_shape(&mut object)?,
        "path" => NodeKind::Path(parse_path(&mut object, id, context)?),
        "connector" => NodeKind::Connector(parse_connector(&mut object)?),
        "redacted" => NodeKind::Redacted,
        _ => NodeKind::Unknown {
            children: parse_children(&mut object, id)?,
            node_type,
        },
    };
    if !kind.is_unknown() {
        reject_root_entries(&object, id, kind.type_name())?;
    }
    if !kind.is_unknown() && object.contains("layouts") {
        return Err(DocumentError::new(
            ErrorCode::InvalidLayout,
            Some(id),
            format!("{} nodes cannot have layouts", kind.type_name()),
        ));
    }
    if object.contains("children") {
        return Err(DocumentError::new(
            ErrorCode::InvalidChildren,
            Some(id),
            format!("{} nodes cannot have children", kind.type_name()),
        ));
    }
    let frames = match object.take("frames") {
        Some(frames) if kind.accepts_frames() => parse_frames(frames, id)?,
        Some(_) => {
            return Err(DocumentError::new(
                ErrorCode::InvalidFrame,
                Some(id),
                format!("{} nodes cannot have frames", kind.type_name()),
            ));
        }
        None => BTreeMap::new(),
    };
    let (style, style_preset) = if kind.is_unknown() {
        (None, None)
    } else {
        let style = object
            .take("style")
            .map(|style| parse_style(style, id, &kind))
            .transpose()?
            .flatten();
        (style, parse_style_preset_hint(&mut object, id, &kind)?)
    };
    let (name, locked) = if kind.is_unknown() || matches!(kind, NodeKind::Redacted) {
        (None, false)
    } else {
        parse_layer_fields(&mut object, id, &kind)?
    };
    if matches!(kind, NodeKind::Redacted) {
        validate_redacted_marker(&object, &frames, id)?;
    }
    Ok(Node {
        kind,
        frames,
        style,
        style_preset,
        name,
        locked,
        extra: object.into_fields(),
    })
}

fn parse_layer_fields(
    object: &mut Object,
    id: Id,
    kind: &NodeKind,
) -> Result<(Option<String>, bool), DocumentError> {
    object.set_code(ErrorCode::InvalidNode);
    let name = object.optional_string(NAME_FIELD)?;
    let locked = object.optional_bool(LOCKED_FIELD)?.unwrap_or(false);
    let is_root = DocumentKind::of_root(kind).is_some();
    if is_root && name.is_some() {
        return Err(DocumentError::new(
            ErrorCode::InvalidNode,
            Some(id),
            "the root node cannot have a name; the title is its name",
        ));
    }
    if is_root && locked {
        return Err(DocumentError::new(
            ErrorCode::InvalidNode,
            Some(id),
            "the root node cannot be locked",
        ));
    }
    if let Some(name) = &name {
        validate_name(name, MAX_NODE_NAME_LENGTH, object)?;
    }
    Ok((name, locked))
}

fn validate_redacted_marker(
    object: &Object,
    frames: &BTreeMap<Breakpoint, Frame>,
    id: Id,
) -> Result<(), DocumentError> {
    if object.has_fields() {
        return Err(DocumentError::new(
            ErrorCode::InvalidNode,
            Some(id),
            "redacted nodes must only have an id and frames",
        ));
    }
    if frames.values().any(|frame| !frame.extra.is_empty()) {
        return Err(DocumentError::new(
            ErrorCode::InvalidFrame,
            Some(id),
            "frames of redacted nodes must not have other fields",
        ));
    }
    Ok(())
}

fn parse_own_layouts(
    object: &mut Object,
    node: Id,
    rules: &LayoutRules,
) -> Result<BTreeMap<Breakpoint, Layout>, DocumentError> {
    object
        .take("layouts")
        .map(|layouts| parse_layouts(layouts, node, rules))
        .transpose()
        .map(Option::unwrap_or_default)
}

fn parse_children(object: &mut Object, node: Id) -> Result<Option<Vec<Id>>, DocumentError> {
    let Some(value) = object.take("children") else {
        return Ok(None);
    };
    let Value::Array(values) = value else {
        return Err(DocumentError::new(
            ErrorCode::InvalidChildren,
            Some(node),
            "`children` must be an array",
        ));
    };
    if values.len() > MAX_NODES {
        return Err(DocumentError::new(
            ErrorCode::LimitExceeded,
            Some(node),
            format!("a node must not have more than {MAX_NODES} children"),
        ));
    }
    values
        .iter()
        .map(|value| {
            Id::from_json(value).ok_or_else(|| {
                DocumentError::new(
                    ErrorCode::InvalidId,
                    Some(node),
                    "children must be lowercase hyphenated UUIDs",
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

fn parse_heading(
    object: &mut Object,
    id: Id,
    context: &mut Context,
) -> Result<NodeKind, DocumentError> {
    let content = parse_content(object.array("content")?, id, context)?;
    if !has_visible_text(&content) {
        context.defer_in_draft(DocumentError::new(
            ErrorCode::InvalidText,
            Some(id),
            "headings must contain text that is not only whitespace",
        ))?;
    }
    Ok(NodeKind::Heading { content })
}

fn parse_facts(
    object: &mut Object,
    id: Id,
    context: &mut Context,
) -> Result<NodeKind, DocumentError> {
    let values = object.array("entries")?;
    if values.is_empty() {
        context.defer_in_draft(object.error("facts nodes must contain at least one entry"))?;
    }
    context.count_content_items(values.len(), id)?;
    let entries = values
        .into_iter()
        .map(|value| {
            let mut entry =
                Object::from_value(value, ErrorCode::InvalidNode, Some(id), "a fact entry")?;
            let entry_id = context.take_element_id(&mut entry)?;
            let label = parse_content(entry.array("label")?, entry_id, context)?;
            let value = parse_content(entry.array("value")?, entry_id, context)?;
            Ok(FactEntry {
                id: entry_id,
                label,
                value,
                extra: entry.into_fields(),
            })
        })
        .collect::<Result<Vec<_>, DocumentError>>()?;
    Ok(NodeKind::Facts { entries })
}

fn parse_shape(object: &mut Object) -> Result<NodeKind, DocumentError> {
    object.set_code(ErrorCode::InvalidShape);
    let shape = object.choice(
        "shape",
        &[
            ("rectangle", ShapeKind::Rectangle),
            ("ellipse", ShapeKind::Ellipse),
            ("triangle", ShapeKind::Triangle),
            ("right-triangle", ShapeKind::RightTriangle),
            ("diamond", ShapeKind::Diamond),
            ("parallelogram", ShapeKind::Parallelogram),
            ("trapezoid", ShapeKind::Trapezoid),
            ("pentagon", ShapeKind::Pentagon),
            ("hexagon", ShapeKind::Hexagon),
            ("octagon", ShapeKind::Octagon),
            ("star", ShapeKind::Star),
            ("arrow", ShapeKind::Arrow),
            ("double-arrow", ShapeKind::DoubleArrow),
            ("chevron", ShapeKind::Chevron),
            ("cross", ShapeKind::Cross),
            ("speech-bubble", ShapeKind::SpeechBubble),
        ],
    )?;
    let fill = object.string("fill")?;
    if !is_color(&fill) {
        return Err(object.error("fill must be a color in the form #rrggbb or #rrggbbaa"));
    }
    Ok(NodeKind::Shape { shape, fill })
}

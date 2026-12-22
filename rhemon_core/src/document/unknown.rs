// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashSet;

use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    Block, BlockKind, Breakpoint, Chart, Connector, Document, DocumentError, ErrorCode, Id, Inline,
    InlineKind, Layout, LayoutKind, MarkKind, Node, NodeKind, Path, Source, Style, Table,
};

#[derive(Serialize)]
enum Fragment<'a> {
    Node {
        node_type: &'a str,
        children: Option<&'a [Id]>,
        fields: &'a Map<String, Value>,
    },
    Layout {
        breakpoint: Breakpoint,
        mode: &'a str,
        fields: &'a Map<String, Value>,
    },
    Block {
        block_type: &'a str,
        fields: &'a Map<String, Value>,
    },
    Inline {
        inline_type: &'a str,
        fields: &'a Map<String, Value>,
    },
    Mark {
        mark_type: &'a str,
        fields: &'a Map<String, Value>,
    },
    Field {
        owner: FieldOwner,
        key: &'a str,
        value: &'a Value,
    },
}

#[derive(Debug, Clone, Copy, Serialize)]
enum FieldOwner {
    Document,
    Layout(Breakpoint),
    ColumnGrid(Breakpoint),
    Source,
    Node,
    Frame(Breakpoint),
    Block,
    ListItem,
    FactEntry,
    PathPoint,
    PathHandle,
    Stroke,
    Crop,
    Style(&'static str),
    Swatch,
    StylePreset,
    PresetStyle(&'static str),
    Table(&'static str),
    Chart(&'static str),
    Connector(&'static str),
    Inline,
    Mark,
}

impl Document {
    pub fn check_unknown_content(&self, base: Option<&Document>) -> Result<(), DocumentError> {
        ensure_in_base(
            &document_fragments(self),
            || base.map(document_fragments).unwrap_or_default(),
            None,
        )?;
        for (&id, source) in self.sources() {
            ensure_in_base(
                &source_fragments(source),
                || {
                    base.and_then(|base| base.sources().get(&id))
                        .map(source_fragments)
                        .unwrap_or_default()
                },
                Some(id),
            )?;
        }
        for (&id, node) in self.nodes() {
            ensure_in_base(
                &node_fragments(node),
                || {
                    base.and_then(|base| base.node(id))
                        .map(node_fragments)
                        .unwrap_or_default()
                },
                Some(id),
            )?;
        }
        Ok(())
    }
}

fn ensure_in_base<'a>(
    fragments: &[Fragment<'_>],
    base_fragments: impl FnOnce() -> Vec<Fragment<'a>>,
    location: Option<Id>,
) -> Result<(), DocumentError> {
    if fragments.is_empty() {
        return Ok(());
    }
    let known: HashSet<String> = base_fragments()
        .iter()
        .filter_map(|fragment| serde_json::to_string(fragment).ok())
        .collect();
    let all_known = fragments.iter().all(|fragment| {
        serde_json::to_string(fragment).is_ok_and(|fragment| known.contains(&fragment))
    });
    if all_known {
        return Ok(());
    }
    Err(DocumentError::new(
        ErrorCode::UnknownContent,
        location,
        "unknown content is only accepted unchanged from the base revision",
    ))
}

fn document_fragments(document: &Document) -> Vec<Fragment<'_>> {
    let mut fragments = Vec::new();
    push_fields(&mut fragments, FieldOwner::Document, document.extra());
    fragments
}

fn source_fragments(source: &Source) -> Vec<Fragment<'_>> {
    let mut fragments = Vec::new();
    if let Source::Item { extra, .. } = source {
        push_fields(&mut fragments, FieldOwner::Source, extra);
    }
    fragments
}

fn node_fragments(node: &Node) -> Vec<Fragment<'_>> {
    let mut fragments = Vec::new();
    if let NodeKind::Unknown {
        node_type,
        children,
    } = &node.kind
    {
        fragments.push(Fragment::Node {
            node_type,
            children: children.as_deref(),
            fields: &node.extra,
        });
    } else {
        push_fields(&mut fragments, FieldOwner::Node, &node.extra);
    }
    for (&breakpoint, frame) in &node.frames {
        push_fields(&mut fragments, FieldOwner::Frame(breakpoint), &frame.extra);
    }
    if let Some(style) = &node.style {
        push_style(&mut fragments, style, FieldOwner::Style);
    }
    match &node.kind {
        NodeKind::Article {
            layouts,
            palette,
            style_presets,
            ..
        }
        | NodeKind::Profile {
            layouts,
            palette,
            style_presets,
            ..
        } => {
            for (&breakpoint, layout) in layouts {
                push_layout(&mut fragments, breakpoint, layout);
            }
            for swatch in palette {
                push_fields(&mut fragments, FieldOwner::Swatch, &swatch.extra);
            }
            for preset in style_presets {
                push_fields(&mut fragments, FieldOwner::StylePreset, &preset.extra);
                push_style(&mut fragments, &preset.style, FieldOwner::PresetStyle);
            }
        }
        NodeKind::Group { layouts, .. } => {
            for (&breakpoint, layout) in layouts {
                push_layout(&mut fragments, breakpoint, layout);
            }
        }
        NodeKind::Heading { content } => push_content(&mut fragments, content),
        NodeKind::Text { blocks } => {
            for block in blocks {
                push_block(&mut fragments, block);
            }
        }
        NodeKind::Figure { crop, caption, .. } => {
            if let Some(crop) = crop {
                push_fields(&mut fragments, FieldOwner::Crop, &crop.extra);
            }
            push_caption(&mut fragments, caption.as_deref());
        }
        NodeKind::Facts { entries } => {
            for entry in entries {
                push_fields(&mut fragments, FieldOwner::FactEntry, &entry.extra);
                push_content(&mut fragments, &entry.label);
                push_content(&mut fragments, &entry.value);
            }
        }
        NodeKind::Table(table) => push_table(&mut fragments, table),
        NodeKind::Chart(chart) => push_chart(&mut fragments, chart),
        NodeKind::Formula(formula) => push_caption(&mut fragments, formula.caption.as_deref()),
        NodeKind::Path(path) => push_path(&mut fragments, path),
        NodeKind::Connector(connector) => push_connector(&mut fragments, connector),
        NodeKind::Section { .. }
        | NodeKind::Shape { .. }
        | NodeKind::Redacted
        | NodeKind::Unknown { .. } => {}
    }
    fragments
}

fn push_style<'a>(
    fragments: &mut Vec<Fragment<'a>>,
    style: &'a Style,
    owner: fn(&'static str) -> FieldOwner,
) {
    let mut push = |path, fields| push_fields(fragments, owner(path), fields);
    push("style", &style.extra);
    if let Some(typography) = &style.typography {
        push("typography", &typography.extra);
    }
    if let Some(background) = &style.background {
        push("background", &background.extra);
        if let Some(gradient) = &background.gradient {
            push("gradient", &gradient.extra);
            for stop in &gradient.stops {
                push("stop", &stop.extra);
            }
        }
        if let Some(image) = &background.image {
            push("image", &image.extra);
        }
    }
    if let Some(border) = &style.border {
        push("border", &border.extra);
    }
    for shadow in &style.shadows {
        push("shadow", &shadow.extra);
    }
}

fn push_table<'a>(fragments: &mut Vec<Fragment<'a>>, table: &'a Table) {
    push_caption(fragments, table.caption.as_deref());
    for column in &table.columns {
        push_fields(fragments, FieldOwner::Table("column"), &column.extra);
    }
    if let Some(lines) = &table.lines {
        push_fields(fragments, FieldOwner::Table("lines"), &lines.extra);
    }
    for row in &table.rows {
        push_fields(fragments, FieldOwner::Table("row"), &row.extra);
        for cell in &row.cells {
            push_fields(fragments, FieldOwner::Table("cell"), &cell.look.extra);
            push_content(fragments, &cell.content);
        }
    }
}

fn push_chart<'a>(fragments: &mut Vec<Fragment<'a>>, chart: &'a Chart) {
    for series in &chart.series {
        push_fields(fragments, FieldOwner::Chart("series"), &series.extra);
    }
    push_fields(fragments, FieldOwner::Chart("xAxis"), &chart.x_axis.extra);
    push_fields(fragments, FieldOwner::Chart("yAxis"), &chart.y_axis.extra);
    push_caption(fragments, chart.caption.as_deref());
}

fn push_connector<'a>(fragments: &mut Vec<Fragment<'a>>, connector: &'a Connector) {
    for (path, fields) in [
        ("from", &connector.from.extra),
        ("to", &connector.to.extra),
        ("stroke", &connector.stroke.extra),
    ] {
        push_fields(fragments, FieldOwner::Connector(path), fields);
    }
}

fn push_caption<'a>(fragments: &mut Vec<Fragment<'a>>, caption: Option<&'a [Inline]>) {
    push_content(fragments, caption.unwrap_or_default());
}

fn push_path<'a>(fragments: &mut Vec<Fragment<'a>>, path: &'a Path) {
    for point in &path.points {
        push_fields(fragments, FieldOwner::PathPoint, &point.extra);
        for handle in [&point.handle_in, &point.handle_out].into_iter().flatten() {
            push_fields(fragments, FieldOwner::PathHandle, &handle.extra);
        }
    }
    if let Some(stroke) = &path.stroke {
        push_fields(fragments, FieldOwner::Stroke, &stroke.extra);
    }
}

fn push_layout<'a>(fragments: &mut Vec<Fragment<'a>>, breakpoint: Breakpoint, layout: &'a Layout) {
    match &layout.kind {
        LayoutKind::Unknown { mode } => fragments.push(Fragment::Layout {
            breakpoint,
            mode,
            fields: &layout.extra,
        }),
        LayoutKind::Free { column_grid, .. } => {
            push_fields(fragments, FieldOwner::Layout(breakpoint), &layout.extra);
            if let Some(column_grid) = column_grid {
                push_fields(
                    fragments,
                    FieldOwner::ColumnGrid(breakpoint),
                    &column_grid.extra,
                );
            }
        }
        LayoutKind::Auto { .. } => {
            push_fields(fragments, FieldOwner::Layout(breakpoint), &layout.extra);
        }
    }
}

fn push_block<'a>(fragments: &mut Vec<Fragment<'a>>, block: &'a Block) {
    match &block.kind {
        BlockKind::Paragraph { content, .. } => {
            push_fields(fragments, FieldOwner::Block, &block.extra);
            push_content(fragments, content);
        }
        BlockKind::Quote {
            content,
            attribution,
            ..
        } => {
            push_fields(fragments, FieldOwner::Block, &block.extra);
            push_content(fragments, content);
            push_content(fragments, attribution.as_deref().unwrap_or_default());
        }
        BlockKind::List { items, .. } => {
            push_fields(fragments, FieldOwner::Block, &block.extra);
            for item in items {
                push_fields(fragments, FieldOwner::ListItem, &item.extra);
                push_content(fragments, &item.content);
            }
        }
        BlockKind::Unknown { block_type } => fragments.push(Fragment::Block {
            block_type,
            fields: &block.extra,
        }),
    }
}

fn push_content<'a>(fragments: &mut Vec<Fragment<'a>>, content: &'a [Inline]) {
    for inline in content {
        if let InlineKind::Unknown { inline_type } = &inline.kind {
            fragments.push(Fragment::Inline {
                inline_type,
                fields: &inline.extra,
            });
            continue;
        }
        push_fields(fragments, FieldOwner::Inline, &inline.extra);
        let InlineKind::Text { marks, .. } = &inline.kind else {
            continue;
        };
        for mark in marks {
            if let MarkKind::Unknown { mark_type } = &mark.kind {
                fragments.push(Fragment::Mark {
                    mark_type,
                    fields: &mark.extra,
                });
            } else {
                push_fields(fragments, FieldOwner::Mark, &mark.extra);
            }
        }
    }
}

fn push_fields<'a>(
    fragments: &mut Vec<Fragment<'a>>,
    owner: FieldOwner,
    fields: &'a Map<String, Value>,
) {
    fragments.extend(
        fields
            .iter()
            .map(|(key, value)| Fragment::Field { owner, key, value }),
    );
}

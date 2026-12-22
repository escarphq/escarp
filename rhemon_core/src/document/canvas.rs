// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeMap;

use super::{
    Breakpoint, Document, DocumentError, DocumentKind, ErrorCode, Frame, Id, Layout, LayoutKind,
    Node, NodeKind, ShapeKind,
    limits::{MAX_ARTICLE_CANVAS_HEIGHT, MAX_PROFILE_CANVAS_HEIGHT},
};

const BREAKPOINTS: [Breakpoint; 3] = [Breakpoint::Compact, Breakpoint::Medium, Breakpoint::Wide];
const ROUNDING_TOLERANCE: f64 = 0.001;
const MAX_VISIBLE_STROKE_REACH: f64 = 48.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CanvasKey {
    pub container: Id,
    pub breakpoint: Breakpoint,
}

#[derive(Clone, Copy)]
struct FreeLayout {
    source: Breakpoint,
    width: f64,
    height: f64,
    padding_bottom: f64,
}

#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Clone, Copy)]
struct Placement {
    origin: Point,
    scale: f64,
    rotation: f64,
}

struct Member<'a> {
    node: &'a Node,
    frame: &'a Frame,
}

struct Canvas {
    key: CanvasKey,
    source: Breakpoint,
    height: f64,
    rendered_height: f64,
}

#[derive(Clone, Copy)]
struct Surroundings {
    container: Option<FreeLayout>,
    width: f64,
    unit: f64,
}

impl Document {
    pub fn canvas_heights(&self) -> BTreeMap<CanvasKey, u64> {
        self.measure_canvases()
            .into_iter()
            .map(|canvas| (canvas.key, canvas.height as u64))
            .collect()
    }

    pub fn check_canvas_heights(&self, base: Option<&Document>) -> Result<(), DocumentError> {
        let Some(limit) = self.max_canvas_height() else {
            return Ok(());
        };
        let too_tall: Vec<Canvas> = self
            .measure_canvases()
            .into_iter()
            .filter(|canvas| canvas.rendered_height > f64::from(limit))
            .collect();
        if too_tall.is_empty() {
            return Ok(());
        }
        let known: BTreeMap<CanvasKey, f64> = base
            .map(|base| {
                base.measure_canvases()
                    .into_iter()
                    .map(|canvas| (canvas.key, canvas.rendered_height))
                    .collect()
            })
            .unwrap_or_default();
        let grown = too_tall.into_iter().find(|canvas| {
            known
                .get(&canvas.key)
                .is_none_or(|known| canvas.rendered_height > *known)
        });
        let Some(canvas) = grown else {
            return Ok(());
        };
        Err(DocumentError::new(
            ErrorCode::CanvasTooTall,
            Some(canvas.key.container),
            format!(
                "the {} layout is {} pixels tall, at most {limit} are allowed",
                canvas.source.as_str(),
                canvas.rendered_height
            ),
        ))
    }

    fn max_canvas_height(&self) -> Option<u32> {
        let root = self.node(self.root())?;
        DocumentKind::of_root(&root.kind).map(|kind| match kind {
            DocumentKind::Article => MAX_ARTICLE_CANVAS_HEIGHT,
            DocumentKind::Profile => MAX_PROFILE_CANVAS_HEIGHT,
        })
    }

    fn measure_canvases(&self) -> Vec<Canvas> {
        let mut canvases = Vec::new();
        for breakpoint in BREAKPOINTS {
            let page = Surroundings {
                container: None,
                width: widest_container(breakpoint),
                unit: 1.0,
            };
            let mut pending = vec![(self.root(), page)];
            while let Some((id, surroundings)) = pending.pop() {
                let Some(node) = self.node(id) else {
                    continue;
                };
                let layout = find_free_layout(node, breakpoint);
                let frame = surroundings
                    .container
                    .and_then(|container| node.frames.get(&container.source));
                let width = match (layout, frame) {
                    (Some(layout), _) if id == self.root() => layout.width,
                    (_, Some(frame)) => frame.width * surroundings.unit,
                    _ => surroundings.width,
                };
                if let Some(layout) = layout
                    && frame.is_none()
                {
                    let height = self.measure_canvas(node, &layout, breakpoint);
                    canvases.push(Canvas {
                        key: CanvasKey {
                            container: id,
                            breakpoint,
                        },
                        source: layout.source,
                        height,
                        rendered_height: (height * (width / layout.width).max(1.0)).round(),
                    });
                }
                let inner = if node.kind.is_layout_container() {
                    Surroundings {
                        container: layout,
                        width,
                        unit: layout.map_or(1.0, |layout| width / layout.width),
                    }
                } else {
                    surroundings
                };
                pending.extend(node.children().iter().map(|&child| (child, inner)));
            }
        }
        canvases
    }

    fn measure_canvas(&self, node: &Node, layout: &FreeLayout, breakpoint: Breakpoint) -> f64 {
        let canvas = Placement {
            origin: Point { x: 0.0, y: 0.0 },
            scale: 1.0,
            rotation: 0.0,
        };
        self.members(node, layout)
            .iter()
            .map(|member| {
                let padding = if spans_canvas(member.frame, layout) {
                    0.0
                } else {
                    layout.padding_bottom
                };
                let bottom = self.measure_bottom(member, &canvas, breakpoint) + padding;
                (bottom - ROUNDING_TOLERANCE).ceil()
            })
            .fold(layout.height, f64::max)
    }

    fn measure_bottom(
        &self,
        member: &Member<'_>,
        container: &Placement,
        breakpoint: Breakpoint,
    ) -> f64 {
        let frame = member.frame;
        let height = self.measure_box_height(member, breakpoint);
        let rotation = container.rotation + frame.rotation.to_radians();
        let center = container.locate(Point {
            x: frame.x + frame.width / 2.0,
            y: frame.y + height / 2.0,
        });
        let reach = vertical_reach(&member.node.kind, frame.width, height, rotation);
        let bottom = center.y + container.scale * reach;
        let Some(layout) = find_free_layout(member.node, breakpoint) else {
            return bottom;
        };
        let box_placement = Placement {
            origin: center,
            scale: container.scale,
            rotation,
        };
        let content = Placement {
            origin: box_placement.locate(Point {
                x: -frame.width / 2.0,
                y: -height / 2.0,
            }),
            scale: container.scale * frame.width / layout.width,
            rotation,
        };
        self.members(member.node, &layout)
            .iter()
            .map(|child| self.measure_bottom(child, &content, breakpoint))
            .fold(bottom, f64::max)
    }

    fn measure_box_height(&self, member: &Member<'_>, breakpoint: Breakpoint) -> f64 {
        let frame = member.frame;
        let Some(layout) = find_free_layout(member.node, breakpoint) else {
            return frame.height;
        };
        let content = self
            .members(member.node, &layout)
            .iter()
            .map(|child| child.frame.y + self.measure_box_height(child, breakpoint))
            .fold(layout.height, f64::max);
        frame.height.max(content * frame.width / layout.width)
    }

    fn members(&self, container: &Node, layout: &FreeLayout) -> Vec<Member<'_>> {
        let mut members = Vec::new();
        let mut pending = container.children().to_vec();
        while let Some(id) = pending.pop() {
            let Some(node) = self.node(id) else {
                continue;
            };
            if node.kind.is_placeable()
                && let Some(frame) = node.frames.get(&layout.source)
            {
                members.push(Member { node, frame });
            }
            if !node.kind.is_layout_container() {
                pending.extend_from_slice(node.children());
            }
        }
        members
    }
}

impl Placement {
    fn locate(&self, point: Point) -> Point {
        let (sin, cos) = self.rotation.sin_cos();
        Point {
            x: self.origin.x + self.scale * (point.x * cos - point.y * sin),
            y: self.origin.y + self.scale * (point.x * sin + point.y * cos),
        }
    }
}

fn find_free_layout(node: &Node, breakpoint: Breakpoint) -> Option<FreeLayout> {
    let (source, layout) = find_own_layout(node.kind.layouts()?, breakpoint)?;
    match &layout.kind {
        LayoutKind::Free {
            width,
            height,
            padding_bottom,
            ..
        } => Some(FreeLayout {
            source,
            width: f64::from(*width),
            height: f64::from(*height),
            padding_bottom: f64::from(*padding_bottom),
        }),
        LayoutKind::Auto { .. } | LayoutKind::Unknown { .. } => None,
    }
}

fn find_own_layout(
    layouts: &BTreeMap<Breakpoint, Layout>,
    breakpoint: Breakpoint,
) -> Option<(Breakpoint, &Layout)> {
    let sources: &[Breakpoint] = match breakpoint {
        Breakpoint::Compact => &[Breakpoint::Compact],
        Breakpoint::Medium => &[Breakpoint::Medium, Breakpoint::Wide],
        Breakpoint::Wide => &[Breakpoint::Wide],
    };
    sources
        .iter()
        .find_map(|&source| layouts.get(&source).map(|layout| (source, layout)))
}

fn spans_canvas(frame: &Frame, layout: &FreeLayout) -> bool {
    frame.rotation == 0.0 && frame.x <= 0.0 && frame.x + frame.width >= layout.width
}

fn vertical_reach(kind: &NodeKind, width: f64, height: f64, rotation: f64) -> f64 {
    let stroke = match kind {
        NodeKind::Path(path) => path.stroke.as_ref().map_or(0.0, |stroke| {
            (stroke.width / 2.0).min(MAX_VISIBLE_STROKE_REACH)
        }),
        _ => 0.0,
    };
    let (sin, cos) = rotation.sin_cos();
    let horizontal = (width / 2.0 + stroke) * sin.abs();
    let vertical = (height / 2.0 + stroke) * cos.abs();
    match kind {
        NodeKind::Shape {
            shape: ShapeKind::Ellipse,
            ..
        } => horizontal.hypot(vertical),
        _ => horizontal + vertical,
    }
}

fn widest_container(breakpoint: Breakpoint) -> f64 {
    match breakpoint {
        Breakpoint::Compact => 640.0,
        Breakpoint::Medium => 1_024.0,
        Breakpoint::Wide => 1_280.0,
    }
}

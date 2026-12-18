//! Repairs of the layout between `compute_layout` and `render_svg`.
//!
//! mermaid-rs-renderer 0.3.1 has drawing errors that no `LayoutConfig` value fixes.
//! This module changes our copy of the layout, not the crate.
//! Each repair touches only the parts that fail its rule.
//!
//! - [`end_markers`]: a state end dot can stand beside its state, not below it.
//! - [`label_gap`]: a flowchart label can fill almost all of a short gap between 2 nodes, so
//!   no line shows beside it.
//! - [`arrow_end`]: a flowchart edge can end with a piece that runs along the side of its
//!   target, so the arrowhead lies on the border.
//! - [`labels`]: a label can touch a node or another label.

mod arrow_end;
mod end_markers;
mod label_gap;
mod labels;

use mermaid_rs_renderer::layout::DiagramData;
use mermaid_rs_renderer::{DiagramKind, Direction, Layout, NodeLayout};

/// The margin of the canvas around the diagram.
const MARGIN: f32 = 8.0;

/// A box from `(x0, y0)` to `(x1, y1)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// The left side.
    pub x0: f32,
    /// The top side.
    pub y0: f32,
    /// The right side.
    pub x1: f32,
    /// The bottom side.
    pub y1: f32,
}

impl Rect {
    /// The box of a node.
    #[must_use]
    pub fn of(n: &NodeLayout) -> Self {
        Self {
            x0: n.x,
            y0: n.y,
            x1: n.x + n.width,
            y1: n.y + n.height,
        }
    }

    /// The box with its center at `c`, half width `hw` and half height `hh`.
    #[must_use]
    pub fn around(c: (f32, f32), hw: f32, hh: f32) -> Self {
        Self {
            x0: c.0 - hw,
            y0: c.1 - hh,
            x1: c.0 + hw,
            y1: c.1 + hh,
        }
    }

    /// True when the 2 boxes share area or a side.
    #[must_use]
    pub fn touches(&self, other: &Self) -> bool {
        self.x0 <= other.x1 && other.x0 <= self.x1 && self.y0 <= other.y1 && other.y0 <= self.y1
    }

    fn grow(&self, by: f32) -> Self {
        Self {
            x0: self.x0 - by,
            y0: self.y0 - by,
            x1: self.x1 + by,
            y1: self.y1 + by,
        }
    }

    fn inside(&self, outer: &Self) -> bool {
        self.x0 >= outer.x0 && self.y0 >= outer.y0 && self.x1 <= outer.x1 && self.y1 <= outer.y1
    }

    fn center(&self) -> (f32, f32) {
        (self.x0.midpoint(self.x1), self.y0.midpoint(self.y1))
    }

    /// The box with x and y swapped, so that a left-right layout reads as top-down.
    fn flip(self, on: bool) -> Self {
        if on {
            Self {
                x0: self.y0,
                y0: self.x0,
                x1: self.y1,
                y1: self.x1,
            }
        } else {
            self
        }
    }
}

fn flip(p: (f32, f32), on: bool) -> (f32, f32) {
    if on { (p.1, p.0) } else { p }
}

/// True for a top-down or a left-right layout, `None` for the other directions.
///
/// The repairs read a left-right layout with x and y swapped (see [`Rect::flip`]).
fn swapped(direction: Direction) -> Option<bool> {
    match direction {
        Direction::TopDown => Some(false),
        Direction::LeftRight => Some(true),
        Direction::BottomTop | Direction::RightLeft => None,
    }
}

/// Repairs the layout of a flowchart or a state diagram. Other kinds stay as they are.
pub fn repair(direction: Direction, layout: &mut Layout) {
    match layout.kind {
        DiagramKind::State => end_markers::repair(direction, layout),
        DiagramKind::Flowchart => {
            label_gap::repair(direction, layout);
            arrow_end::repair(layout);
        }
        _ => {}
    }
    labels::repair(layout);
}

/// Sets the canvas to the parts of the diagram plus the margin, so that the old place of a
/// moved end dot leaves no empty strip.
fn fit_canvas(layout: &mut Layout) {
    let mut right = 0.0_f32;
    let mut bottom = 0.0_f32;
    let mut add = |r: Rect| {
        right = right.max(r.x1);
        bottom = bottom.max(r.y1);
    };
    layout
        .nodes
        .values()
        .filter(|n| !n.hidden)
        .for_each(|n| add(Rect::of(n)));
    for s in &layout.subgraphs {
        add(Rect::around(
            (s.x + s.width / 2.0, s.y + s.height / 2.0),
            s.width / 2.0,
            s.height / 2.0,
        ));
    }
    for p in layout.edges.iter().flat_map(|e| &e.points) {
        add(Rect::around(*p, 0.0, 0.0));
    }
    label_boxes(layout).into_iter().flatten().for_each(&mut add);
    if let DiagramData::Graph { state_notes } = &layout.diagram {
        for n in state_notes {
            add(Rect::around(
                (n.x + n.width / 2.0, n.y + n.height / 2.0),
                n.width / 2.0,
                n.height / 2.0,
            ));
        }
    }
    layout.width = right + MARGIN;
    layout.height = bottom + MARGIN;
}

/// The padding and the scale of an edge label box, as `render_svg` draws it.
///
/// The values come from `edge_label_padding` (`layout/label_placement.rs`) and from the
/// smaller font of a state diagram (`render.rs`).
fn label_frame(kind: DiagramKind) -> Option<(f32, f32, f32)> {
    match kind {
        DiagramKind::State => Some((3.0, 1.6, 0.85)),
        DiagramKind::Flowchart => Some((4.5, 2.2, 1.0)),
        _ => None,
    }
}

/// The box of each edge label that `render_svg` draws, in edge order. An edge without a
/// label has `None`.
#[must_use]
pub fn label_boxes(layout: &Layout) -> Vec<Option<Rect>> {
    let Some((px, py, scale)) = label_frame(layout.kind) else {
        return vec![None; layout.edges.len()];
    };
    layout
        .edges
        .iter()
        .map(|e| {
            let (label, at) = (e.label.as_ref()?, e.label_anchor?);
            Some(Rect::around(
                at,
                label.width * scale / 2.0 + px,
                label.height * scale / 2.0 + py,
            ))
        })
        .collect()
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

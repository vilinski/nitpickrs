//! Repairs of the layout between `compute_layout` and `render_svg`.
//!
//! mermaid-rs-renderer 0.3.1 has 3 drawing errors that no `LayoutConfig` value fixes.
//! This module changes our copy of the layout, not the crate.
//!
//! - A state end dot can stand beside its state, not below it.
//!   The rank gaps grow for the edge labels, but the end marker keeps its old position.
//!   `separate_state_pseudostate_markers` (`layout/mod.rs`) then moves it sideways, and the
//!   edge goes into the state. [`end_markers`] puts the dot after its states again.
//! - State edge labels can overlap. Only flowchart labels get a de-overlap pass
//!   (`deoverlap_flowchart_center_labels`, `layout/label_placement.rs`).
//! - A flowchart label on a short edge can touch a node.
//!   `move_flowchart_labels_off_own_edges` (`layout/label_placement.rs`) does not check nodes.
//!
//! [`labels`] moves each label that touches a node or an earlier label to the nearest free place.

use mermaid_rs_renderer::layout::DiagramData;
use mermaid_rs_renderer::{DiagramKind, Direction, Layout, NodeLayout};

/// The gap from the states to the end dot, as the renderer draws it without labels.
const RANK_GAP: f32 = 24.0;
/// The smallest gap from an end dot to its states before the repair moves it.
const MIN_GAP: f32 = 8.0;
/// The smallest gap from a moved end dot to another node.
const NODE_GAP: f32 = 8.0;
/// The margin of the canvas around the diagram.
const MARGIN: f32 = 8.0;
/// The smallest gap from a label box to a node or to another label box.
const LABEL_GAP: f32 = 3.0;
/// The farthest a label moves from its place.
const REACH: f32 = 80.0;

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

/// Repairs the layout of a flowchart or a state diagram. Other kinds stay as they are.
pub fn repair(direction: Direction, layout: &mut Layout) {
    if layout.kind == DiagramKind::State {
        end_markers(direction, layout);
    }
    labels(layout);
}

/// The ids of the state end markers that are no member of a composite state.
fn end_marker_ids(layout: &Layout) -> Vec<String> {
    layout
        .nodes
        .keys()
        .filter(|id| id.starts_with("__end_") && id.ends_with("__"))
        .filter(|id| !layout.subgraphs.iter().any(|s| s.nodes.contains(id)))
        .cloned()
        .collect()
}

/// Puts each end dot after its states, and draws each edge to it as a straight line.
///
/// Only a top-down or a left-right layout gets this repair.
fn end_markers(direction: Direction, layout: &mut Layout) {
    let horizontal = match direction {
        Direction::TopDown => false,
        Direction::LeftRight => true,
        Direction::BottomTop | Direction::RightLeft => return,
    };
    let mut moved = false;
    for id in end_marker_ids(layout) {
        moved |= move_marker(layout, &id, horizontal);
    }
    if moved {
        fit_canvas(layout);
    }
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

/// Moves 1 end dot after its states. Returns true when it moved.
fn move_marker(layout: &mut Layout, id: &str, h: bool) -> bool {
    let Some(marker) = layout.nodes.get(id).map(|n| Rect::of(n).flip(h)) else {
        return false;
    };
    let sources: Vec<Rect> = layout
        .edges
        .iter()
        .filter(|e| e.to == id)
        .filter_map(|e| layout.nodes.get(&e.from))
        .map(|n| Rect::of(n).flip(h))
        .collect();
    let Some(bottom) = sources.iter().map(|r| r.y1).reduce(f32::max) else {
        return false;
    };
    if marker.y0 >= bottom + MIN_GAP {
        return false;
    }
    let (w, size) = (marker.x1 - marker.x0, marker.y1 - marker.y0);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a diagram has far fewer than 2^23 states"
    )]
    let cx = sources.iter().map(|r| r.center().0).sum::<f32>() / sources.len() as f32;
    let others: Vec<Rect> = layout
        .nodes
        .values()
        .filter(|n| n.id != id && !n.hidden)
        .map(|n| Rect::of(n).flip(h))
        .collect();
    let mut y0 = bottom + RANK_GAP;
    let mut place = Rect {
        x0: cx - w / 2.0,
        y0,
        x1: cx + w / 2.0,
        y1: y0 + size,
    };
    for _ in 0..=others.len() {
        let Some(o) = others.iter().find(|o| place.grow(NODE_GAP).touches(o)) else {
            break;
        };
        y0 = o.y1 + NODE_GAP + 1.0;
        place.y0 = y0;
        place.y1 = y0 + size;
    }
    let real = place.flip(h);
    if let Some(n) = layout.nodes.get_mut(id) {
        n.x = real.x0;
        n.y = real.y0;
    }
    let c = place.center();
    let r = w / 2.0;
    let nodes = &layout.nodes;
    for edge in layout.edges.iter_mut().filter(|e| e.to == id) {
        let Some(from) = nodes.get(&edge.from).map(|n| Rect::of(n).flip(h)) else {
            continue;
        };
        let start = (from.center().0, from.y1);
        let (dx, dy) = (start.0 - c.0, start.1 - c.1);
        let len = dx.hypot(dy).max(f32::EPSILON);
        let end = (c.0 + dx / len * r, c.1 + dy / len * r);
        edge.points = vec![flip(start, h), flip(end, h)];
        if edge.label_anchor.is_some() {
            edge.label_anchor = Some(flip((start.0.midpoint(end.0), start.1.midpoint(end.1)), h));
        }
    }
    true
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

/// Moves each label that touches a node or an earlier label, or that leaves the canvas.
fn labels(layout: &mut Layout) {
    let Some((px, py, scale)) = label_frame(layout.kind) else {
        return;
    };
    let nodes: Vec<Rect> = layout
        .nodes
        .values()
        .filter(|n| !n.hidden && n.anchor_subgraph.is_none())
        .map(Rect::of)
        .collect();
    let canvas = Rect {
        x0: 0.0,
        y0: 0.0,
        x1: layout.width,
        y1: layout.height,
    };
    let mut placed: Vec<Rect> = Vec::new();
    for edge in &mut layout.edges {
        let (Some(label), Some(anchor)) = (&edge.label, edge.label_anchor) else {
            continue;
        };
        let (hw, hh) = (
            label.width * scale / 2.0 + px,
            label.height * scale / 2.0 + py,
        );
        let free = |c: (f32, f32)| {
            let r = Rect::around(c, hw, hh);
            let wide = r.grow(LABEL_GAP);
            r.inside(&canvas)
                && !nodes.iter().any(|n| wide.touches(n))
                && !placed.iter().any(|p| wide.touches(p))
        };
        let best = if free(anchor) {
            anchor
        } else {
            candidates(anchor, &edge.points)
                .filter(|c| free(*c))
                .map(|c| (cost(anchor, c, &edge.points), c))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map_or(anchor, |(_, c)| c)
        };
        edge.label_anchor = Some(best);
        placed.push(Rect::around(best, hw, hh));
    }
}

/// The places to try for a label: points along its own edge, then rings around its place.
fn candidates(anchor: (f32, f32), points: &[(f32, f32)]) -> impl Iterator<Item = (f32, f32)> {
    let along: Vec<(f32, f32)> = points
        .windows(2)
        .flat_map(|s| {
            (0..=32).map(move |i| {
                let t = f32::from(u8::try_from(i).unwrap_or(0)) / 32.0;
                (
                    s[0].0 + (s[1].0 - s[0].0) * t,
                    s[0].1 + (s[1].1 - s[0].1) * t,
                )
            })
        })
        .collect();
    let rings = (1..=40u8).flat_map(move |step| {
        let radius = f32::from(step) * REACH / 40.0;
        (0..16u8).map(move |k| {
            let angle = f32::from(k) * std::f32::consts::TAU / 16.0;
            (
                anchor.0 + radius * angle.cos(),
                anchor.1 + radius * angle.sin(),
            )
        })
    });
    along
        .into_iter()
        .filter(move |c| dist(*c, anchor) <= REACH)
        .chain(rings)
}

/// The cost of a place: the way from the old place plus the distance to the own edge.
fn cost(anchor: (f32, f32), c: (f32, f32), points: &[(f32, f32)]) -> f32 {
    let off = points
        .windows(2)
        .map(|s| segment_distance(c, s[0], s[1]))
        .reduce(f32::min)
        .unwrap_or(0.0);
    dist(anchor, c) + off
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn segment_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    if len <= f32::EPSILON {
        return dist(p, a);
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0);
    dist(p, (a.0 + dx * t, a.1 + dy * t))
}

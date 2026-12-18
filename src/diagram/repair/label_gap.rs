//! A flowchart label can fill almost all of a short gap between 2 nodes.
//!
//! The crate sets the rank gap before it knows the label, so the label box can cover the whole
//! line of a short straight edge. Then the reader sees no line beside the label.
//! [`repair`] widens such a gap: it cuts the layout at the near side of the target and moves
//! each part at or after the cut by the missing length.

use mermaid_rs_renderer::{Direction, Layout};

use super::{Rect, flip, label_boxes, swapped};

/// The length of the line that shows on each side of a label: 14 units, plus 1 unit for the
/// border of the node and the round-off of the SVG numbers.
const LINE: f32 = 15.0;
/// The largest difference of 2 coordinates that still count as the same.
const EPS: f32 = 0.5;

/// Widens each short gap of a straight labeled edge in a top-down or a left-right flowchart.
///
/// A gap stays as it is when the cut line crosses a node.
pub(super) fn repair(direction: Direction, layout: &mut Layout) {
    let Some(h) = swapped(direction) else {
        return;
    };
    for index in 0..layout.edges.len() {
        widen(layout, index, h);
    }
}

/// Widens the gap of the edge at `index` when it is too short. `h` is true for a left-right
/// layout.
fn widen(layout: &mut Layout, index: usize, h: bool) {
    let Some(label) = label_boxes(layout).get(index).copied().flatten() else {
        return;
    };
    let Some(edge) = layout.edges.get(index) else {
        return;
    };
    let rect = |id: &str| layout.nodes.get(id).map(|n| Rect::of(n).flip(h));
    let (Some(from), Some(to)) = (rect(&edge.from), rect(&edge.to)) else {
        return;
    };
    if to.y0 <= from.y1 {
        return;
    }
    let points: Vec<(f32, f32)> = edge.points.iter().map(|p| flip(*p, h)).collect();
    let Some(line) = points.first().map(|p| p.0) else {
        return;
    };
    if points.len() < 2 || points.iter().any(|p| (p.0 - line).abs() > EPS) {
        return;
    }
    let label = label.flip(h);
    let missing = (label.y1 - label.y0) + 2.0 * LINE - (to.y0 - from.y1);
    if missing <= 0.0 {
        return;
    }
    let cut = to.y0;
    let crosses = |y0: f32, y1: f32| y0 < cut - EPS && y1 > cut + EPS;
    if layout
        .nodes
        .values()
        .filter(|n| !n.hidden)
        .map(|n| Rect::of(n).flip(h))
        .any(|r| crosses(r.y0, r.y1))
    {
        return;
    }
    shift(layout, cut, missing, h);
    let middle = from.y1.midpoint(to.y0 + missing);
    if let Some(edge) = layout.edges.get_mut(index) {
        edge.label_anchor = Some(flip((line, middle), h));
    }
}

/// Moves each node, edge point, label and subgraph at or after `cut` by `by` along the main
/// axis, grows each subgraph that the cut crosses, and grows the canvas.
fn shift(layout: &mut Layout, cut: f32, by: f32, h: bool) {
    let after = |p: (f32, f32)| flip(p, h).1 >= cut - EPS;
    let moved = |p: (f32, f32)| {
        let f = flip(p, h);
        flip((f.0, f.1 + by), h)
    };
    let step = |p: (f32, f32)| if after(p) { moved(p) } else { p };
    for n in layout.nodes.values_mut() {
        (n.x, n.y) = step((n.x, n.y));
    }
    for e in &mut layout.edges {
        for p in &mut e.points {
            *p = step(*p);
        }
        for anchor in [
            &mut e.label_anchor,
            &mut e.start_label_anchor,
            &mut e.end_label_anchor,
        ] {
            *anchor = anchor.map(step);
        }
    }
    for s in &mut layout.subgraphs {
        let r = Rect {
            x0: s.x,
            y0: s.y,
            x1: s.x + s.width,
            y1: s.y + s.height,
        }
        .flip(h);
        if r.y0 >= cut - EPS {
            (s.x, s.y) = moved((s.x, s.y));
        } else if r.y1 > cut {
            if h {
                s.width += by;
            } else {
                s.height += by;
            }
        }
    }
    if h {
        layout.width += by;
    } else {
        layout.height += by;
    }
}

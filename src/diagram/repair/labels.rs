//! A label can touch a node or another label.
//!
//! Only flowchart labels get a de-overlap pass in the crate
//! (`deoverlap_flowchart_center_labels`, `layout/label_placement.rs`), and
//! `move_flowchart_labels_off_own_edges` does not check nodes.
//! [`repair`] moves each label that touches a node or an earlier label to the nearest free place.

use mermaid_rs_renderer::Layout;

use super::{Rect, dist, label_frame};

/// The smallest gap from a label box to a node or to another label box.
const LABEL_GAP: f32 = 3.0;
/// The farthest a label moves from its place.
const REACH: f32 = 80.0;

/// Moves each label that touches a node or an earlier label, or that leaves the canvas.
pub(super) fn repair(layout: &mut Layout) {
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

fn segment_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    if len <= f32::EPSILON {
        return dist(p, a);
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0);
    dist(p, (a.0 + dx * t, a.1 + dy * t))
}

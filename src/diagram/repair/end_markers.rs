//! A state end dot can stand beside its state, not below it.
//!
//! The rank gaps grow for the edge labels, but the end marker keeps its old position.
//! `separate_state_pseudostate_markers` (`layout/mod.rs`) then moves it sideways, and the edge
//! goes into the state. [`repair`] puts the dot after its states again.

use mermaid_rs_renderer::{Direction, Layout};

use super::{Rect, fit_canvas, flip, swapped};

/// The gap from the states to the end dot, as the renderer draws it without labels.
const RANK_GAP: f32 = 24.0;
/// The smallest gap from an end dot to its states before the repair moves it.
const MIN_GAP: f32 = 8.0;
/// The smallest gap from a moved end dot to another node.
const NODE_GAP: f32 = 8.0;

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
pub(super) fn repair(direction: Direction, layout: &mut Layout) {
    let Some(horizontal) = swapped(direction) else {
        return;
    };
    let mut moved = false;
    for id in end_marker_ids(layout) {
        moved |= move_marker(layout, &id, horizontal);
    }
    if moved {
        fit_canvas(layout);
    }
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

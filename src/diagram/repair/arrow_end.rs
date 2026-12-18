//! A flowchart edge can end badly at its target.
//!
//! The crate routes an edge around other nodes and then joins it to a port of the target.
//! The last piece can then be very short, so the arrowhead turns, or it can run along a side of
//! the target, so the arrowhead lies on the border.
//! [`repair`] makes the last piece end straight on the side of the target that it faces, at
//! least [`CORNER`] units from a corner of the target.

use mermaid_rs_renderer::{Layout, NodeLayout, NodeShape};

use super::{Rect, dist, flip};

/// The shortest last piece of an edge with an arrowhead.
const MIN_PIECE: f32 = 12.0;
/// The smallest distance from the end of an edge to a corner of its target.
const CORNER: f32 = 12.0;
/// The distance from a corner of the target to a moved end.
const INSET: f32 = 20.0;
/// The largest difference of 2 coordinates that still count as the same.
const EPS: f32 = 0.5;

/// Repairs the end of each flowchart edge with an arrowhead.
pub(super) fn repair(layout: &mut Layout) {
    let boxes: Vec<(String, Rect)> = layout
        .nodes
        .values()
        .filter(|n| !n.hidden && n.anchor_subgraph.is_none())
        .map(|n| (n.id.clone(), Rect::of(n)))
        .collect();
    for edge in &mut layout.edges {
        if !edge.arrow_end {
            continue;
        }
        let Some(target) = layout.nodes.get(&edge.to) else {
            continue;
        };
        let others: Vec<Rect> = boxes
            .iter()
            .filter(|(id, _)| *id != edge.from && *id != edge.to)
            .map(|(_, r)| *r)
            .collect();
        if let Some(points) = end(&edge.points, target, &others) {
            edge.points = points;
        }
    }
}

/// The new points of an edge to `target`, or `None` when the end stays as it is.
///
/// `others` are the boxes of the nodes that the new pieces must not touch.
fn end(points: &[(f32, f32)], target: &NodeLayout, others: &[Rect]) -> Option<Vec<(f32, f32)>> {
    let mut path = points.to_vec();
    let n = path.len();
    if n < 3 {
        return None;
    }
    let dropped =
        dist(path[n - 2], path[n - 1]) < MIN_PIECE && square(path[n - 3], path[n - 2], path[n - 1]);
    if dropped {
        path.pop();
    }
    let n = path.len();
    let (start, stop) = (path[n - 2], path[n - 1]);
    // `h` is true for a horizontal last piece. The code reads it with x and y swapped, so that
    // the last piece always runs along y.
    let h = (start.1 - stop.1).abs() <= EPS;
    if !h && (start.0 - stop.0).abs() > EPS {
        return None;
    }
    let (fa, fb) = (flip(start, h), flip(stop, h));
    let bounds = Rect::of(target).flip(h);
    let down = fb.1 > fa.1;
    let outside = if down {
        fa.1 <= bounds.y0 - MIN_PIECE
    } else {
        fa.1 >= bounds.y1 + MIN_PIECE
    };
    if !outside || bounds.x1 - bounds.x0 < 2.0 * INSET {
        return None;
    }
    let cross = if fa.0 < bounds.x0 + CORNER || fa.0 > bounds.x1 - CORNER {
        fa.0.clamp(bounds.x0 + INSET, bounds.x1 - INSET)
    } else {
        fa.0
    };
    let moved = (cross - fa.0).abs() > EPS;
    if !moved && !dropped {
        return None;
    }
    let tip = (cross, border(target, h, down, cross)?);
    let corner = (cross, fa.1);
    let mut pieces = vec![(corner, tip)];
    if moved {
        let before = flip(*path.get(n.checked_sub(3)?)?, h);
        // The piece before must be at a right angle and must keep its direction.
        if (before.1 - fa.1).abs() > EPS || (fa.0 - before.0) * (cross - before.0) <= 0.0 {
            return None;
        }
        pieces.push((before, corner));
    }
    let blocked = pieces.iter().any(|(s, e)| {
        let piece = Rect {
            x0: s.0.min(e.0),
            y0: s.1.min(e.1),
            x1: s.0.max(e.0),
            y1: s.1.max(e.1),
        }
        .flip(h);
        others.iter().any(|o| piece.touches(o))
    });
    if blocked {
        return None;
    }
    path[n - 2] = flip(corner, h);
    path[n - 1] = flip(tip, h);
    Some(path)
}

/// True when the piece `a` to `b` and the piece `b` to `c` are at a right angle.
fn square(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let first_vertical = (a.0 - b.0).abs() <= EPS && (a.1 - b.1).abs() > EPS;
    let first_horizontal = (a.1 - b.1).abs() <= EPS && (a.0 - b.0).abs() > EPS;
    let last_vertical = (b.0 - c.0).abs() <= EPS && (b.1 - c.1).abs() > EPS;
    let last_horizontal = (b.1 - c.1).abs() <= EPS && (b.0 - c.0).abs() > EPS;
    (first_vertical && last_horizontal) || (first_horizontal && last_vertical)
}

/// The coordinate along the last piece where the drawn border of `target` is, at the cross
/// coordinate `cross`. All values are in the frame that [`flip`] gives for `h`.
///
/// `down` is true when the edge comes to the low side of the frame. Only a box and a cylinder
/// have a border that the repair knows. Each other shape gives `None`.
fn border(target: &NodeLayout, h: bool, down: bool, cross: f32) -> Option<f32> {
    let bounds = Rect::of(target).flip(h);
    let flat = if down { bounds.y0 } else { bounds.y1 };
    match target.shape {
        NodeShape::Rectangle | NodeShape::RoundRect | NodeShape::Subroutine => Some(flat),
        // A cylinder has straight sides at the left and at the right.
        NodeShape::Cylinder if h => Some(flat),
        NodeShape::Cylinder => {
            // `render.rs` draws the top and the bottom as half ellipses with these radii.
            let ry = (target.height * 0.12).clamp(6.0, 14.0);
            let rx = target.width / 2.0;
            let ratio = (cross - (bounds.x0 + rx)) / rx;
            let root = (1.0 - ratio * ratio).max(0.0).sqrt();
            Some(if down {
                bounds.y0 + ry - ry * root
            } else {
                bounds.y1 - ry + ry * root
            })
        }
        _ => None,
    }
}

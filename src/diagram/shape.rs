//! The shapes of the nodes in the SVG of the renderer.
//!
//! The renderer writes no id on a node.
//! It draws all nodes last, in a fixed order, and each node is its shape and its label text,
//! all inside the box of the node.
//! So the cleaner reads the top-level elements from the end, and gives each element to the node
//! whose box contains it, in the reverse draw order.
//! The first element that is not in the box of the current or of the next node ends the search.

use super::clean::Mark;
use super::colors::Paint;

/// The box of a node that the renderer draws, in draw order.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeBox {
    /// The address and the quote of the node, or `None` for a node without an address (`[*]`).
    pub mark: Option<Mark>,
    /// The left side.
    pub x: f32,
    /// The top side.
    pub y: f32,
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
    /// The colors of the node.
    pub paint: Paint,
}

/// A distance in pixels by which an element can go out of the box of its node.
const TOLERANCE: f32 = 1.0;

/// The bounds of an element: the left, top, right and bottom side.
pub type Bounds = [f32; 4];

/// A top-level element of the cleaned SVG.
#[derive(Debug, Clone, PartialEq)]
pub struct Top {
    /// The start of the element in the output.
    pub start: usize,
    /// The end of the element in the output.
    pub end: usize,
    /// The bounds, or `None` when the element cannot be a part of a node.
    pub bounds: Option<Bounds>,
}

/// The top-level elements that one node draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// The index of the node in the list of boxes.
    pub node: usize,
    /// The index of the first element.
    pub first: usize,
    /// The index of the last element.
    pub last: usize,
}

/// The bounds of an element of a node shape, or `None` for each other element.
///
/// A text has the bounds of its anchor point.
/// An element of an edge, an element with a `transform` and an unknown element have no bounds.
#[must_use]
pub fn bounds(name: &str, attrs: &[(String, String)]) -> Option<Bounds> {
    let text = |key: &str| {
        attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    let value = |key: &str| text(key).and_then(|v| v.trim().parse::<f32>().ok());
    if text("transform").is_some() || text("data-edge-id").is_some() {
        return None;
    }
    match name {
        "rect" => {
            let (x, y) = (value("x")?, value("y")?);
            Some([x, y, x + value("width")?, y + value("height")?])
        }
        "circle" => {
            let (x, y, r) = (value("cx")?, value("cy")?, value("r")?);
            Some([x - r, y - r, x + r, y + r])
        }
        "ellipse" => {
            let (x, y) = (value("cx")?, value("cy")?);
            let (rx, ry) = (value("rx")?, value("ry")?);
            Some([x - rx, y - ry, x + rx, y + ry])
        }
        "line" => {
            let (x1, y1, x2, y2) = (value("x1")?, value("y1")?, value("x2")?, value("y2")?);
            Some([x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2)])
        }
        "polygon" | "polyline" => polygon(text("points")?),
        "text" => {
            let (x, y) = (value("x")?, value("y")?);
            Some([x, y, x, y])
        }
        _ => None,
    }
}

/// The bounds of the `points` of a polygon.
fn polygon(points: &str) -> Option<Bounds> {
    let numbers: Vec<f32> = points
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    if numbers.is_empty() || !numbers.len().is_multiple_of(2) {
        return None;
    }
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for [x, y] in numbers.as_chunks::<2>().0 {
        b = [b[0].min(*x), b[1].min(*y), b[2].max(*x), b[3].max(*y)];
    }
    Some(b)
}

/// Tells if the bounds are in the box of the node.
fn inside(b: Bounds, node: &NodeBox) -> bool {
    b[0] >= node.x - TOLERANCE
        && b[1] >= node.y - TOLERANCE
        && b[2] <= node.x + node.width + TOLERANCE
        && b[3] <= node.y + node.height + TOLERANCE
}

/// Gives the last top-level elements to the nodes, in the reverse draw order.
///
/// The result has the last node first.
#[must_use]
pub fn runs(tops: &[Top], nodes: &[NodeBox]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut next = nodes.len();
    for (i, top) in tops.iter().enumerate().rev() {
        let Some(b) = top.bounds else { break };
        if let Some(run) = runs.last_mut().filter(|r| inside(b, &nodes[r.node])) {
            run.first = i;
            continue;
        }
        match next.checked_sub(1) {
            Some(n) if inside(b, &nodes[n]) => {
                runs.push(Run {
                    node: n,
                    first: i,
                    last: i,
                });
                next = n;
            }
            _ => break,
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(x: f32, y: f32) -> NodeBox {
        NodeBox {
            mark: None,
            x,
            y,
            width: 10.0,
            height: 10.0,
            paint: Paint::default(),
        }
    }

    fn top(bounds: Option<Bounds>) -> Top {
        Top {
            start: 0,
            end: 0,
            bounds,
        }
    }

    #[test]
    fn a_polygon_has_the_bounds_of_its_points() {
        assert_eq!(polygon("1,2 5,0 3,9"), Some([1.0, 0.0, 5.0, 9.0]));
        assert_eq!(polygon("1,2 5"), None);
        assert_eq!(polygon("a,b"), None);
    }

    #[test]
    fn each_node_gets_its_elements_until_an_element_of_no_node() {
        let nodes = [node(0.0, 0.0), node(20.0, 0.0)];
        let tops = [
            // A cluster around both nodes, then an arrow head, then the 2 nodes.
            top(Some([-5.0, -5.0, 40.0, 20.0])),
            top(None),
            top(Some([0.0, 0.0, 10.0, 10.0])),
            top(Some([5.0, 5.0, 5.0, 5.0])),
            top(Some([20.0, 0.0, 30.0, 10.0])),
            top(Some([22.0, 2.0, 28.0, 8.0])),
            top(Some([25.0, 5.0, 25.0, 5.0])),
        ];
        assert_eq!(
            runs(&tops, &nodes),
            [
                Run {
                    node: 1,
                    first: 4,
                    last: 6
                },
                Run {
                    node: 0,
                    first: 2,
                    last: 3
                },
            ]
        );
    }

    #[test]
    fn a_cluster_around_the_first_node_is_not_a_part_of_it() {
        let nodes = [node(0.0, 0.0)];
        let tops = [
            top(Some([-5.0, -5.0, 15.0, 15.0])),
            top(Some([0.0, 0.0, 10.0, 10.0])),
        ];
        assert_eq!(
            runs(&tops, &nodes),
            [Run {
                node: 0,
                first: 1,
                last: 1
            }]
        );
    }
}

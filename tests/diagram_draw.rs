//! Tests of 3 drawing errors of mermaid-rs-renderer 0.3.1, measured from the numbers of the
//! cleaned SVG. The diagrams come from the pictures of the Request diagramcolor#01.
//!
//! - The state labels "no action" and "notes sent" overlapped.
//! - The state edge from Reviewed to the end dot was a curve that went into the state.
//! - The flowchart label "no" touched the node Database.

mod svg;

use nitpickrs::diagram::render;
use svg::{Element, elements, node_groups};

const FIXTURE: &str = include_str!("fixtures/diagram_request.md");

/// The mermaid blocks of the fixture: flowchart, state and sequence.
fn sources() -> Vec<&'static str> {
    FIXTURE
        .split("```mermaid\n")
        .skip(1)
        .map(|b| &b[..b.find("```").expect("a closed block")])
        .collect()
}

/// A box from `(x0, y0)` to `(x1, y1)`.
#[derive(Debug, Clone, Copy)]
struct Rect {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

impl Rect {
    fn of(e: &Element) -> Self {
        match e.name.as_str() {
            "rect" => {
                let (x, y) = (e.num("x"), e.num("y"));
                Rect {
                    x0: x,
                    y0: y,
                    x1: x + e.num("width"),
                    y1: y + e.num("height"),
                }
            }
            "ellipse" => {
                let (cx, cy, rx, ry) = (e.num("cx"), e.num("cy"), e.num("rx"), e.num("ry"));
                Rect {
                    x0: cx - rx,
                    y0: cy - ry,
                    x1: cx + rx,
                    y1: cy + ry,
                }
            }
            "polygon" => {
                let points = numbers(e.get("points"));
                let xs = points.iter().step_by(2);
                let ys = points.iter().skip(1).step_by(2);
                Rect {
                    x0: xs.clone().copied().fold(f64::MAX, f64::min),
                    y0: ys.clone().copied().fold(f64::MAX, f64::min),
                    x1: xs.copied().fold(f64::MIN, f64::max),
                    y1: ys.copied().fold(f64::MIN, f64::max),
                }
            }
            other => panic!("no box for <{other}>"),
        }
    }

    fn union(self, o: Self) -> Self {
        Rect {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }

    /// True when the boxes overlap or share a border.
    fn touches(&self, o: &Self) -> bool {
        self.x0 <= o.x1 && o.x0 <= self.x1 && self.y0 <= o.y1 && o.y0 <= self.y1
    }

    fn inside(&self, o: &Self) -> bool {
        self.x0 >= o.x0 && self.y0 >= o.y0 && self.x1 <= o.x1 && self.y1 <= o.y1
    }
}

/// The numbers in a list such as `points` or `viewBox`.
fn numbers(text: &str) -> Vec<f64> {
    text.split([' ', ','])
        .filter(|t| !t.is_empty())
        .map(|t| t.parse().unwrap_or_else(|e| panic!("{t:?}: {e}")))
        .collect()
}

/// The box of the whole picture, from the `viewBox` of the SVG.
fn canvas(list: &[Element]) -> Rect {
    let v = numbers(list[0].get("viewBox"));
    Rect {
        x0: v[0],
        y0: v[1],
        x1: v[0] + v[2],
        y1: v[1] + v[3],
    }
}

/// The label boxes of the edges: the address and the box.
fn labels(list: &[Element]) -> Vec<(&str, Rect)> {
    list.iter()
        .filter(|e| e.name == "rect" && e.get("fill") == "var(--dg-lf)")
        .map(|e| (e.get("data-at"), Rect::of(e)))
        .collect()
}

/// The box of the node `id` with its border line: all shapes of its group.
fn node_box(list: &[Element], id: &str) -> Rect {
    let groups = node_groups(list, id);
    let group = groups.first().unwrap_or_else(|| panic!("no node {id}"));
    let r = group
        .iter()
        .filter(|e| ["rect", "ellipse", "polygon"].contains(&e.name.as_str()))
        .map(Rect::of)
        .reduce(Rect::union)
        .unwrap_or_else(|| panic!("no shape in {id}"));
    // The border line is 1 wide, half of it is outside the shape.
    Rect {
        x0: r.x0 - 0.5,
        y0: r.y0 - 0.5,
        x1: r.x1 + 0.5,
        y1: r.y1 + 0.5,
    }
}

/// The ids of all nodes of the SVG.
fn node_ids(list: &[Element]) -> Vec<&str> {
    list.iter()
        .filter(|e| e.name == "g" && e.get("class") == "node")
        .filter_map(|e| e.get("data-at").rsplit_once("/node:").map(|(_, id)| id))
        .collect()
}

/// Each label box is fully in the picture and touches no other label box and no node.
fn assert_free_labels(svg: &str) {
    let list = elements(svg);
    let labels = labels(&list);
    assert!(!labels.is_empty(), "{svg}");
    let canvas = canvas(&list);
    for (i, (at, r)) in labels.iter().enumerate() {
        assert!(r.inside(&canvas), "{at} {r:?} is not in {canvas:?}");
        for (other, o) in &labels[i + 1..] {
            assert!(!r.touches(o), "{at} {r:?} touches {other} {o:?}");
        }
        for id in node_ids(&list) {
            let n = node_box(&list, id);
            assert!(!r.touches(&n), "{at} {r:?} touches the node {id} {n:?}");
        }
    }
}

#[test]
fn no_state_label_box_overlaps_another_and_each_is_fully_visible() {
    let svg = render(sources()[1], "d", 1).expect("the state diagram").svg;
    assert_free_labels(&svg);
    let list = elements(&svg);
    let quotes: Vec<&str> = list
        .iter()
        .filter(|e| e.name == "rect" && e.get("fill") == "var(--dg-lf)")
        .map(|e| e.get("data-q"))
        .collect();
    assert_eq!(quotes, ["page shown", "no action", "notes sent"]);
}

/// The points of a path with only `M` and `L` commands. A curve fails the test.
fn line_points(d: &str) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    for part in d.split_whitespace() {
        if part == "M" || part == "L" {
            continue;
        }
        let (x, y) = part
            .split_once(',')
            .unwrap_or_else(|| panic!("the path has more than lines: {d}"));
        let parse = |t: &str| t.parse::<f64>().unwrap_or_else(|e| panic!("{t:?}: {e}"));
        points.push((parse(x), parse(y)));
    }
    points
}

#[test]
fn the_edge_to_the_end_dot_is_straight_and_ends_on_the_dot_border() {
    for source in [
        sources()[1].to_owned(),
        format!("{}    Timeout --> [*]\n", sources()[1]),
    ] {
        let svg = render(&source, "d", 1).expect("the state diagram").svg;
        let list = elements(&svg);
        let ring = list
            .iter()
            .filter(|e| e.name == "circle" && e.get("fill") == "var(--dg-ns)")
            .collect::<Vec<_>>();
        assert_eq!(ring.len(), 1, "{svg}");
        let (cx, cy, r) = (ring[0].num("cx"), ring[0].num("cy"), ring[0].num("r"));
        let edges: Vec<usize> = list
            .iter()
            .enumerate()
            .filter(|(_, e)| e.name == "g" && e.get("data-at").ends_with("->[*]"))
            .map(|(i, _)| i)
            .collect();
        assert!(!edges.is_empty(), "{svg}");
        for i in edges {
            let at = list[i].get("data-at");
            let line = list[i + 1..]
                .iter()
                .find(|e| e.get("class") == "edgePath")
                .expect("the line of the edge");
            let d = line.get("d");
            assert!(!d.contains(['Q', 'C', 'A', 'S', 'T']), "{at}: {d}");
            let points = line_points(d);
            let (start, end) = (points[0], points[points.len() - 1]);
            for p in &points {
                // Each point is on the line from the start to the end point.
                let cross =
                    (end.0 - start.0) * (p.1 - start.1) - (end.1 - start.1) * (p.0 - start.0);
                assert!(cross.abs() < 0.5, "{at}: {d}");
            }
            let distance = (end.0 - cx).hypot(end.1 - cy);
            assert!(
                distance >= r - 0.01 && distance <= r + 1.0,
                "{at}: the end {end:?} is {distance} from the dot middle, the dot radius is {r}"
            );
        }
    }
}

#[test]
fn the_flowchart_label_no_does_not_touch_the_node_database() {
    let svg = render(sources()[0], "d", 1).expect("the flowchart").svg;
    let list = elements(&svg);
    let (_, no) = labels(&list)
        .into_iter()
        .find(|(at, _)| at.ends_with("edge:Cached->DB"))
        .expect("the label no");
    let db = node_box(&list, "DB");
    assert!(!no.touches(&db), "no {no:?} touches Database {db:?}");
    assert_free_labels(&svg);
}

#[test]
fn the_fixture_has_the_3_diagram_types() {
    let starts: Vec<&str> = sources()
        .iter()
        .map(|s| s.lines().next().unwrap_or_default())
        .collect();
    assert_eq!(
        starts,
        ["flowchart LR", "stateDiagram-v2", "sequenceDiagram"]
    );
    let svg = render(sources()[2], "d", 1)
        .expect("the sequence diagram")
        .svg;
    assert_eq!(node_ids(&elements(&svg)).len(), 10, "{svg}");
}

/// The elements of the line of the edge whose address ends with `edge:<pair>`.
fn edge_line<'a>(list: &'a [Element], pair: &str) -> &'a Element {
    let end = format!("edge:{pair}");
    let i = list
        .iter()
        .position(|e| e.name == "g" && e.get("data-at").ends_with(&end))
        .unwrap_or_else(|| panic!("no edge {pair}"));
    list[i + 1..]
        .iter()
        .find(|e| e.get("class") == "edgePath")
        .expect("the line of the edge")
}

/// The last straight piece of a path with `M`, `L` and `Q` commands: its start and end point.
fn last_piece(d: &str) -> ((f64, f64), (f64, f64)) {
    let mut points = Vec::new();
    let mut last = ' ';
    for part in d.split_whitespace() {
        if let Some(c) = part.chars().next().filter(char::is_ascii_alphabetic) {
            last = c;
            continue;
        }
        let (x, y) = part.split_once(',').unwrap_or_else(|| panic!("{d}"));
        let parse = |t: &str| t.parse::<f64>().unwrap_or_else(|e| panic!("{t:?}: {e}"));
        points.push((last, (parse(x), parse(y))));
    }
    let n = points.len();
    assert!(
        n >= 2 && points[n - 1].0 == 'L',
        "the path ends with no line: {d}"
    );
    (points[n - 2].1, points[n - 1].1)
}

/// The distance from `p` to the drawn outline of a cylinder: the top of the top ellipse, the
/// 2 sides and the bottom of the bottom ellipse.
fn cylinder_outline_distance(list: &[Element], id: &str, p: (f64, f64)) -> f64 {
    let group = node_groups(list, id)[0];
    let ellipses: Vec<&Element> = group.iter().filter(|e| e.name == "ellipse").collect();
    let side = group.iter().find(|e| e.name == "rect").expect("the body");
    let (x0, x1) = (side.num("x"), side.num("x") + side.num("width"));
    let (y0, y1) = (side.num("y"), side.num("y") + side.num("height"));
    let mut outline = Vec::new();
    for (e, up) in [(ellipses[0], -1.0), (ellipses[1], 1.0)] {
        let (cx, cy, rx, ry) = (e.num("cx"), e.num("cy"), e.num("rx"), e.num("ry"));
        for i in 0..=2000 {
            let t = std::f64::consts::PI * f64::from(i) / 2000.0;
            outline.push((cx - rx * t.cos(), cy + up * ry * t.sin()));
        }
    }
    for i in 0..=500 {
        let y = y0 + (y1 - y0) * f64::from(i) / 500.0;
        outline.push((x0, y));
        outline.push((x1, y));
    }
    outline
        .iter()
        .map(|o| (o.0 - p.0).hypot(o.1 - p.1))
        .fold(f64::MAX, f64::min)
}

#[test]
fn the_edge_yes_ends_straight_on_the_cache() {
    let svg = render(sources()[0], "d", 1).expect("the flowchart").svg;
    let list = elements(&svg);
    let d = edge_line(&list, "Cached->Cache").get("d");
    let (start, end) = last_piece(d);
    let length = (end.0 - start.0).hypot(end.1 - start.1);
    assert!(length >= 12.0, "the last piece is {length} long: {d}");
    let (dx, dy) = ((end.0 - start.0).abs(), (end.1 - start.1).abs());
    assert!(
        dx < 0.01 || dy < 0.01,
        "the last piece is not straight: {d}"
    );
    let distance = cylinder_outline_distance(&list, "Cache", end);
    assert!(
        distance <= 2.0,
        "the end {end:?} is {distance} from the Cache: {d}"
    );
    // The piece comes from outside, so the arrowhead points into the shape, not along it.
    let cache = node_box(&list, "Cache");
    let middle = (start.0.midpoint(end.0), start.1.midpoint(end.1));
    let outside = Rect {
        x0: middle.0,
        y0: middle.1,
        x1: middle.0,
        y1: middle.1,
    };
    assert!(
        !outside.touches(&cache),
        "the last piece runs along the Cache {cache:?}: {d}"
    );
    assert!(
        end.0 >= cache.x0 + 12.0 && end.0 <= cache.x1 - 12.0 && start.1 < end.1,
        "the edge does not end on the top of the Cache {cache:?}: {d}"
    );
}

#[test]
fn the_edge_no_shows_its_line_beside_the_label() {
    let svg = render(sources()[0], "d", 1).expect("the flowchart").svg;
    let list = elements(&svg);
    let d = edge_line(&list, "Cached->DB").get("d");
    let points = line_points(d);
    let (start, end) = (points[0], points[points.len() - 1]);
    assert!(
        (start.1 - end.1).abs() < 0.01,
        "the edge is not straight: {d}"
    );
    let (_, no) = labels(&list)
        .into_iter()
        .find(|(at, _)| at.ends_with("edge:Cached->DB"))
        .expect("the label no");
    let (cached, db) = (node_box(&list, "Cached"), node_box(&list, "DB"));
    assert!(start.0 <= cached.x1 && end.0 >= db.x0, "{d}");
    let before = no.x0 - cached.x1;
    let after = db.x0 - no.x1;
    assert!(
        before >= 14.0,
        "{before} between Cached? and no {no:?}: {d}"
    );
    assert!(after >= 14.0, "{after} between no {no:?} and Database: {d}");
    assert_free_labels(&svg);
}

/// The width of the diagram block of the review page in px.
const BLOCK: f64 = 632.0;

/// The size of the text of an SVG in the block, in px.
fn text_px(svg: &str) -> f64 {
    let list = elements(svg);
    let width = list[0].num("width");
    let view = numbers(list[0].get("viewBox"))[2];
    let font = list
        .iter()
        .filter(|e| e.name == "text")
        .map(|e| e.num("font-size"))
        .fold(f64::MAX, f64::min);
    font * width / view * (BLOCK / width).min(1.0)
}

#[test]
fn the_sequence_text_is_at_least_10_px_in_the_block() {
    let svg = render(sources()[2], "d", 1)
        .expect("the sequence diagram")
        .svg;
    let px = text_px(&svg);
    assert!(px >= 10.0, "the text is {px} px");
    let two = "sequenceDiagram\n    participant A\n    participant B\n    A->>B: hi\n";
    let px = text_px(&render(two, "d", 1).expect("2 participants").svg);
    assert!((px - 13.0).abs() < 0.01, "the text is {px} px");
    for source in [sources()[0], sources()[1]] {
        let svg = render(source, "d", 1).expect("a diagram").svg;
        let list = elements(&svg);
        assert_eq!(
            list[0].get("width"),
            numbers(list[0].get("viewBox"))[2].to_string()
        );
    }
}

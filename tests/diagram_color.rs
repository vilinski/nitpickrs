//! Tests of the node colors: the color by shape and the author colors.

mod svg;

use std::fmt::Write as _;

use nitpickrs::diagram::render;
use svg::{Element, elements, node_groups};

/// The fill, the border and the text color of a node, as the SVG holds them.
#[derive(Debug, PartialEq, Eq)]
struct Paint {
    fill: String,
    stroke: String,
    text: String,
}

/// The scheme colors of 1 color name: `b`, `g`, `a`, `v` or `p`.
fn scheme(color: &str) -> (String, String) {
    (format!("var(--dg-{color}f)"), format!("var(--dg-{color}s)"))
}

/// The paint of 1 node group: the colors of its first shape and of its text.
/// Each other shape of the group must have the same border, and no fill or the same fill.
fn paint_of(group: &[Element]) -> Paint {
    let shapes: Vec<&Element> = group
        .iter()
        .filter(|e| e.name != "text" && e.name != "tspan")
        .collect();
    let first = shapes.first().expect("a shape in the node group");
    for shape in &shapes {
        assert_eq!(shape.get("stroke"), first.get("stroke"), "{}", shape.name);
        assert!(
            ["none", first.get("fill")].contains(&shape.get("fill")),
            "{}: {}",
            shape.name,
            shape.get("fill")
        );
        assert_eq!(shape.get("stroke-dasharray"), "", "{}", shape.name);
        assert!(
            (shape.num("stroke-width") - 1.0).abs() < f64::EPSILON,
            "{}",
            shape.name
        );
    }
    let text = group
        .iter()
        .find(|e| e.name == "text")
        .expect("a label in the node group");
    Paint {
        fill: first.get("fill").to_owned(),
        stroke: first.get("stroke").to_owned(),
        text: text.get("fill").to_owned(),
    }
}

/// The paint of each group of the node `id`.
fn paints(list: &[Element], id: &str) -> Vec<Paint> {
    let groups = node_groups(list, id);
    assert!(!groups.is_empty(), "no node {id}");
    groups.into_iter().map(paint_of).collect()
}

fn paint(fill: &str, stroke: &str, text: &str) -> Paint {
    Paint {
        fill: fill.to_owned(),
        stroke: stroke.to_owned(),
        text: text.to_owned(),
    }
}

/// The scheme paint of 1 color name, with the theme text color.
fn scheme_paint(color: &str) -> Paint {
    let (fill, stroke) = scheme(color);
    paint(&fill, &stroke, "var(--dg-tx)")
}

const FLOW_AUTHORS: &str = "flowchart LR
  classDef hot fill:#ffdddd,stroke:rgb(200, 0, 0),color:#330000
  classDef cool stroke:teal
  classDef same fill:#15243a,stroke:#4d8fe0
  A[Plain] --> B[Hot]:::hot
  B --> C[(Store)]
  class C cool
  C --> D{Styled}
  style D fill:hsl(40, 90%, 60%),color:black,stroke-width:4px,stroke-dasharray:5
  D --> E[Same]
  class E same
";

const STATE_AUTHORS: &str = "stateDiagram-v2
  classDef warn fill:#fff3cd,stroke:#b58105,color:#5c4400
  [*] --> Idle
  Idle --> Busy
  Busy --> [*]
  class Busy warn
";

#[test]
fn a_styled_node_holds_the_author_colors_and_an_unstyled_node_the_scheme() {
    let svg = render(FLOW_AUTHORS, "d", 1).expect("a flowchart").svg;
    let list = elements(&svg);
    let tx = "var(--dg-tx)";
    // `:::` with fill, border and text.
    assert_eq!(paints(&list, "A"), [scheme_paint("b")]);
    assert_eq!(
        paints(&list, "B"),
        [paint("#ffdddd", "rgb(200, 0, 0)", "#330000")]
    );
    // `class` with a border only: the cylinder keeps the green fill.
    assert_eq!(paints(&list, "C"), [paint("var(--dg-gf)", "teal", tx)]);
    // `style` with a fill and a text color: the diamond keeps the amber border.
    // The stroke width and the dash pattern do not go into the SVG (see `paint_of`).
    assert_eq!(
        paints(&list, "D"),
        [paint("hsl(40, 90%, 60%)", "var(--dg-as)", "black")]
    );
    // The colors are equal to the dark blue scheme colors and stay as written.
    assert_eq!(paints(&list, "E"), [paint("#15243a", "#4d8fe0", tx)]);
    assert!(!svg.contains("stroke-width=\"4"), "{svg}");

    let svg = render(STATE_AUTHORS, "d", 1).expect("a state diagram").svg;
    let list = elements(&svg);
    assert_eq!(paints(&list, "Idle"), [scheme_paint("b")]);
    assert_eq!(
        paints(&list, "Busy"),
        [paint("#fff3cd", "#b58105", "#5c4400")]
    );
}

#[test]
fn a_flowchart_node_has_the_color_of_its_shape() {
    let source = "flowchart LR\n  R[Rectangle] --> C[(Cylinder)]\n  C --> D{Diamond}\n  \
                  D --> S([Stadium])\n  S --> H{{Hexagon}}\n";
    let svg = render(source, "d", 1).expect("a flowchart").svg;
    let list = elements(&svg);
    for (id, color) in [("R", "b"), ("C", "g"), ("D", "a"), ("S", "v"), ("H", "b")] {
        assert_eq!(paints(&list, id), [scheme_paint(color)], "{id}");
    }
}

#[test]
fn a_named_state_is_blue_and_the_start_and_end_dots_stay_grey() {
    let source = "stateDiagram-v2\n  [*] --> Waiting\n  Waiting --> Done\n  Done --> [*]\n";
    let svg = render(source, "d", 1).expect("a state diagram").svg;
    let list = elements(&svg);
    for id in ["Waiting", "Done"] {
        assert_eq!(paints(&list, id), [scheme_paint("b")], "{id}");
    }
    let dots: Vec<&Element> = list.iter().filter(|e| e.name == "circle").collect();
    // The start dot, and the ring and the middle of the end dot.
    assert_eq!(dots.len(), 3, "{svg}");
    for dot in dots {
        for name in ["fill", "stroke"] {
            assert!(
                ["var(--dg-ln)", "var(--dg-ns)", "var(--dg-pg)"].contains(&dot.get(name)),
                "{name}={}",
                dot.get(name)
            );
        }
    }
}

#[test]
fn the_participants_take_the_5_colors_in_order_and_both_boxes_are_equal() {
    let ids = ["P1", "P2", "P3", "P4", "P5", "P6"];
    let mut source = String::from("sequenceDiagram\n");
    for id in ids {
        writeln!(source, "  participant {id}").expect("a write to a String");
    }
    source.push_str("  P1->>P2: one\n  P5->>P6: two\n");
    let svg = render(&source, "d", 1).expect("a sequence diagram").svg;
    let list = elements(&svg);
    for (id, color) in ids.into_iter().zip(["b", "g", "a", "v", "p", "b"]) {
        let both = paints(&list, id);
        assert_eq!(both, [scheme_paint(color), scheme_paint(color)], "{id}");
    }
}

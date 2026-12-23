//! Unit tests of the SVG cleaner.

use super::*;
use crate::diagram::colors::Paint;

fn run(svg: &str) -> String {
    let edges = [Mark {
        at: "d/edge:A->B".into(),
        q: "go".into(),
    }];
    clean(
        svg,
        &Marks {
            number: 3,
            notes: true,
            edges: &edges,
            nodes: &[],
        },
    )
    .unwrap()
}

#[test]
fn removes_elements_with_their_content() {
    let out = run(
        "<svg><script>alert(1)</script><foreignObject><div>x</div></foreignObject>\
         <a href=\"https://x\"><text>link</text></a><text>ok</text></svg>",
    );
    assert_eq!(out, "<svg><text>ok</text></svg>");
}

#[test]
fn removes_unsafe_attributes_and_foreign_urls() {
    let out = run("<svg><rect onclick=\"x()\" style=\"fill:red\" href=\"#a\" \
         fill=\"url(https://x/y.svg#a)\" stroke=\"red\" xlink:href=\"#a\"/></svg>");
    assert_eq!(out, "<svg><rect stroke=\"red\"/></svg>");
}

#[test]
fn prefixes_ids_and_their_urls() {
    let out = run(
        "<svg><defs><marker id=\"arrow-0\"><path d=\"M0 0\"/></marker></defs>\
         <path marker-end=\"url(#arrow-0)\" fill=\"url(#gone)\"/></svg>",
    );
    assert_eq!(
        out,
        "<svg><defs><marker id=\"d3-arrow-0\"><path d=\"M0 0\"/></marker></defs>\
         <path marker-end=\"url(#d3-arrow-0)\"/></svg>"
    );
}

#[test]
fn escapes_text_again() {
    let out = run("<svg><text>&lt;script&gt; &amp; &#65;&unknown;</text></svg>");
    assert_eq!(out, "<svg><text>&lt;script&gt; &amp; A</text></svg>");
}

#[test]
fn marks_an_edge_and_its_label() {
    let out = run(
        "<svg><path id=\"edge-0\" data-edge-id=\"edge-0\" d=\"M 0 0\" stroke=\"#fff\"/>\
         <rect data-edge-id=\"edge-0\" x=\"1\" fill=\"#fff\" fill-opacity=\"0\"/>\
         <g data-edge-id=\"edge-0\"><text fill=\"#000\">go</text></g></svg>",
    );
    assert_eq!(
        out,
        "<svg><g class=\"edge\" data-at=\"d/edge:A-&gt;B\" data-q=\"go\">\
         <path d=\"M 0 0\" fill=\"none\" stroke=\"transparent\" stroke-width=\"12\"/>\
         <path id=\"d3-edge-0\" d=\"M 0 0\" stroke=\"#fff\"/></g>\
         <rect x=\"1\" fill=\"var(--dg-lf)\" stroke=\"none\" data-at=\"d/edge:A-&gt;B\" data-q=\"go\"/>\
         <g data-at=\"d/edge:A-&gt;B\" data-q=\"go\"><text fill=\"var(--dg-lt)\">go</text></g></svg>"
    );
}

#[test]
fn a_color_of_the_theme_becomes_its_variable() {
    let out = run("<svg><rect fill=\"#080809\" stroke=\"#47474B\"/>\
         <path fill=\"#232325\" stroke=\"#77777b\" stroke-width=\"1\"/>\
         <text fill=\"#d4d4d5\" stroke=\"red\">t</text>\
         <circle fill=\"var(--x)\" stroke=\"url(https://x/#a)\"/></svg>");
    assert_eq!(
        out,
        "<svg><rect fill=\"var(--dg-pg)\" stroke=\"var(--dg-ns)\"/>\
         <path fill=\"var(--dg-nf)\" stroke=\"var(--dg-ln)\" stroke-width=\"1\"/>\
         <text fill=\"var(--dg-tx)\" stroke=\"red\">t</text>\
         <circle fill=\"var(--x)\"/></svg>"
    );
}

fn node(at: &str, x: f32, y: f32, size: f32) -> NodeBox {
    NodeBox {
        mark: Some(Mark {
            at: at.into(),
            q: at.into(),
        }),
        x,
        y,
        width: size,
        height: size,
        paint: Paint::default(),
    }
}

#[test]
fn groups_the_shape_and_the_text_of_a_diamond_and_a_circle_node() {
    let nodes = [node("A", 8.0, 23.5, 98.5), node("B", 202.55, 23.31, 98.87)];
    let svg = "<svg><path id=\"edge-0\" data-edge-id=\"edge-0\" d=\"M 106,72 L 202,72\"/>\
         <g transform=\"translate(202.55 72.75)\"><polygon points=\"0,0 -7,3 -7,-3\"/></g>\
         <polygon points=\"57.25,23.50 106.50,72.75 57.25,122.00 8.00,72.75\"/>\
         <text x=\"57.25\" y=\"76.00\"><tspan>Decide</tspan></text>\
         <circle cx=\"251.99\" cy=\"72.75\" r=\"49.43\"/>\
         <circle cx=\"251.99\" cy=\"72.75\" r=\"45.43\" fill=\"none\"/>\
         <text x=\"251.99\" y=\"76.00\"><tspan>Round</tspan></text></svg>";
    let edges = [Mark {
        at: "A->B".into(),
        q: String::new(),
    }];
    let out = clean(
        svg,
        &Marks {
            number: 1,
            notes: true,
            edges: &edges,
            nodes: &nodes,
        },
    )
    .unwrap();
    assert!(!out.contains("node-hit"), "{out}");
    assert!(
        out.contains(
            "<g class=\"node\" data-at=\"A\" data-q=\"A\">\
             <polygon points=\"57.25,23.50 106.50,72.75 57.25,122.00 8.00,72.75\"/>\
             <text x=\"57.25\" y=\"76.00\"><tspan>Decide</tspan></text></g>\
             <g class=\"node\" data-at=\"B\" data-q=\"B\">\
             <circle cx=\"251.99\" cy=\"72.75\" r=\"49.43\"/>\
             <circle cx=\"251.99\" cy=\"72.75\" r=\"45.43\" fill=\"none\"/>\
             <text x=\"251.99\" y=\"76.00\"><tspan>Round</tspan></text></g></svg>"
        ),
        "{out}"
    );
    // The arrow head ends on the box of node B, but it stays outside the group.
    assert!(
        out.contains("-7,-3\"/></g><g class=\"node\" data-at=\"A\""),
        "{out}"
    );
}

#[test]
fn a_node_without_an_address_gets_no_group() {
    let nodes = [NodeBox {
        mark: None,
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
        paint: Paint::default(),
    }];
    let out = clean(
        "<svg><circle cx=\"5\" cy=\"5\" r=\"5\"/></svg>",
        &Marks {
            number: 1,
            notes: true,
            edges: &[],
            nodes: &nodes,
        },
    )
    .unwrap();
    assert_eq!(out, "<svg><circle cx=\"5\" cy=\"5\" r=\"5\"/></svg>");
}

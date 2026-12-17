//! Checks of the design reference `docs/design/review-diagram.html`.
//! The page shows a Mermaid diagram in the review page in 5 states, and 1 diagram of each type
//! with the node colors.

use std::fs;

const STATES: [&str; 5] = ["plain", "hover", "card-node", "card-edge", "dot"];
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
/// The colors of the author node in the flowchart example: fill, border and text.
const AUTHOR: [&str; 3] = ["#ffd166", "#b5651d", "#1d1d1f"];
/// The scheme colors of the nodes: the name, the light hex and the dark hex.
const PALETTE: [(&str, &str, &str); 10] = [
    ("bf", "#e8f1fd", "#15243a"),
    ("bs", "#4a86d8", "#4d8fe0"),
    ("gf", "#e6f5ea", "#14301f"),
    ("gs", "#3f9a5a", "#4cc267"),
    ("af", "#fdf2de", "#38290f"),
    ("as", "#c98a1b", "#e0a83a"),
    ("vf", "#f1eafb", "#271f3d"),
    ("vs", "#8a63d2", "#a585f0"),
    ("pf", "#fbe8ed", "#3a1a24"),
    ("ps", "#c9506e", "#f07595"),
];

fn page() -> String {
    fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/docs/design/review-diagram.html"
    ))
    .expect("the design page exists")
}

/// The text of the state `name`, from its `data-state` up to the next one.
fn state<'a>(page: &'a str, name: &str) -> &'a str {
    let start = page
        .find(&format!("data-state=\"{name}\""))
        .unwrap_or_else(|| panic!("no state {name}"));
    let rest = &page[start + 1..];
    let end = rest
        .find("data-state=")
        .map_or(page.len(), |i| start + 1 + i);
    &page[start..end]
}

#[test]
fn the_page_has_the_5_states_once_each() {
    let page = page();
    for name in STATES {
        assert_eq!(
            page.matches(&format!("data-state=\"{name}\"")).count(),
            1,
            "state {name}"
        );
    }
    assert_eq!(page.matches("data-state=").count(), STATES.len());
}

#[test]
fn the_dot_state_has_2_dots_and_the_colored_line() {
    let page = page();
    let dot = state(&page, "dot");
    assert!(dot.contains("class=\"block is-noted\""), "the colored line");
    let dots: Vec<&str> = dot
        .split("<circle class=\"dg-dot\"")
        .skip(1)
        .map(|s| &s[..s.find("/>").expect("closed circle")])
        .collect();
    assert_eq!(dots.len(), 2);
    for d in &dots {
        assert!(
            d.contains("r=\"4\"") && d.contains("fill=\"var(--accent)\""),
            "{d}"
        );
    }
    // The top right corner of "Agent fixes plan" and the middle of "Plan written" to "Human review".
    assert!(
        dots[0].contains("cx=\"390.39\" cy=\"314.71\""),
        "{}",
        dots[0]
    );
    assert!(
        dots[1].contains("cx=\"198.32\" cy=\"84.00\""),
        "{}",
        dots[1]
    );
    for name in STATES.iter().filter(|n| **n != "dot") {
        assert!(!state(&page, name).contains("dg-dot"), "dot in {name}");
    }
}

#[test]
fn the_diagram_follows_the_system_theme_and_has_no_hex_color_in_the_svg() {
    let page = page();
    assert!(page.contains("@media (prefers-color-scheme: dark)"));
    let svg = &page[page.find("<svg").expect("a diagram")..];
    // Only the author node has hex colors: the node Worker of the flowchart example.
    for attribute in ["fill=\"#", "stroke=\"#"] {
        for (i, _) in svg.match_indices(attribute) {
            let value = &svg[i + attribute.len() - 1..];
            let value = &value[..value.find('"').expect("closed value")];
            assert!(AUTHOR.contains(&value), "{attribute}{value}");
            let group = &svg[svg[..i].rfind("<g ").expect("a node group")..i];
            assert!(
                group.contains("/node:Worker\""),
                "{attribute}{value} in {group}"
            );
        }
    }
    for color in AUTHOR {
        assert!(svg.contains(&format!("=\"{color}\"")), "{color}");
    }
    for var in ["bf", "bs", "gf", "gs", "af", "as", "vf", "vs", "pf", "ps"] {
        assert!(svg.contains(&format!("\"var(--dg-{var})\"")), "{var}");
    }
}

#[test]
fn the_page_has_the_palette_in_both_themes_and_1_diagram_of_each_type() {
    let page = page();
    let dark = &page[page
        .find("@media (prefers-color-scheme: dark)")
        .expect("dark")..];
    let light = &page[..page.len() - dark.len()];
    for (var, light_hex, dark_hex) in PALETTE {
        assert!(
            light.contains(&format!("--dg-{var}: {light_hex};")),
            "{var}"
        );
        assert!(dark.contains(&format!("--dg-{var}: {dark_hex};")), "{var}");
    }
    for kind in ["flowchart", "sequence", "state"] {
        assert_eq!(
            page.matches(&format!("data-example=\"{kind}\"")).count(),
            1,
            "{kind}"
        );
    }
}

#[test]
fn the_page_has_no_external_resource_and_no_em_dash() {
    // A marker of an SVG edge points to an id in the same SVG with `url(#`.
    let page = page().replace("url(#", "");
    for bad in [
        "src=",
        "<link",
        "@import",
        "@font-face",
        "url(",
        "<iframe",
        "\u{2014}",
    ] {
        assert!(!page.contains(bad), "the page contains {bad:?}");
    }
    let without_namespace = page.replace(SVG_NAMESPACE, "");
    for scheme in ["http://", "https://", "//"] {
        assert!(
            !without_namespace.contains(scheme),
            "the page has a URL with {scheme}"
        );
    }
}

/// The value of the CSS variable `--<name>` in the first `:root{` line of `css`.
fn root_var<'a>(css: &'a str, name: &str) -> &'a str {
    let root = css
        .lines()
        .find(|l| l.starts_with(":root{"))
        .expect("a :root line");
    let start = root
        .find(&format!("--{name}:"))
        .unwrap_or_else(|| panic!("no --{name}"))
        + name.len()
        + 3;
    let rest = &root[start..];
    &rest[..rest.find([';', '}']).expect("the end of the value")]
}

#[test]
fn the_review_css_has_the_palette_and_keeps_the_line_and_text_colors() {
    let css = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/review.css"))
        .expect("the review styles exist");
    for (var, light, dark) in PALETTE {
        assert_eq!(
            root_var(&css, &format!("dg-{var}")),
            format!("light-dark({light},{dark})"),
            "{var}"
        );
    }
    for (var, value) in [
        ("dg-ln", "var(--dm)"),
        ("dg-tx", "var(--fg)"),
        ("dg-lt", "var(--mut)"),
        ("dg-lf", "var(--bg)"),
    ] {
        assert_eq!(root_var(&css, var), value, "{var}");
    }
}

#[test]
fn the_design_page_and_the_plan_have_the_color_by_meaning() {
    assert!(page().contains("#15243a"));
    let plan = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/docs/plans/20261209-nitpickrs-mvp.md"
    ))
    .expect("the plan exists");
    assert!(plan.contains("color by meaning"));
}

//! Checks of the design reference `docs/design/review-diagram.html`.
//! The page shows a Mermaid diagram in the review page in 5 states.

use std::fs;

const STATES: [&str; 5] = ["plain", "hover", "card-node", "card-edge", "dot"];
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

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
    for attribute in ["fill=\"#", "stroke=\"#"] {
        assert!(!svg.contains(attribute), "{attribute}");
    }
    assert!(svg.contains("fill=\"var(--dg-nf)\""));
}

#[test]
fn the_page_has_no_external_resource_and_no_em_dash() {
    let page = page();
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

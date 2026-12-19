//! Safety tests for the inline SVG of Mermaid blocks.
//!
//! The hostile fixture puts scripts, event handlers, links, styles and external resources into
//! labels, `click` lines, styles and `%%{init}%%`. None of it may reach the page as markup.

use std::path::Path;

use nitpickrs::markdown::render;
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

const HOSTILE: &str = include_str!("fixtures/diagram_hostile.md");
const DIAGRAMS: &str = include_str!("fixtures/diagram.md");

/// The elements that the cleaner keeps. This list is the ticket, not a copy of the code.
const ELEMENTS: [&str; 13] = [
    "svg", "g", "defs", "marker", "path", "rect", "circle", "ellipse", "line", "polyline",
    "polygon", "text", "tspan",
];

/// The attributes that the cleaner keeps, apart from the `fill`, `stroke` and `font-` families.
const ATTRIBUTES: [&str; 34] = [
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "dx",
    "dy",
    "width",
    "height",
    "d",
    "points",
    "refX",
    "refY",
    "markerWidth",
    "markerHeight",
    "markerUnits",
    "orient",
    "pathLength",
    "rotate",
    "transform",
    "text-anchor",
    "dominant-baseline",
    "marker-start",
    "marker-end",
    "viewBox",
    "class",
    "data-at",
    "data-q",
];

/// An element of the SVG: its name and its attributes with decoded values.
struct Element {
    name: String,
    attrs: Vec<(String, String)>,
}

/// The inline SVGs of a page, in order.
fn svgs(html: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find("<svg width=") {
        let end = rest[start..].find("</svg>").expect("an open svg") + start + "</svg>".len();
        out.push(&rest[start..end]);
        rest = &rest[end..];
    }
    out
}

/// Reads all elements of one SVG with quick-xml. The SVG must be well-formed.
fn elements(svg: &str) -> Vec<Element> {
    let mut reader = Reader::from_str(svg);
    let mut out = Vec::new();
    loop {
        match reader
            .read_event()
            .unwrap_or_else(|e| panic!("{e} in {svg}"))
        {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) => {
                let attrs = e
                    .attributes()
                    .map(|a| {
                        let a = a.expect("a well-formed attribute");
                        let value = a
                            .normalized_value(XmlVersion::Implicit1_0)
                            .expect("a decoded value");
                        (
                            String::from_utf8_lossy(a.key.as_ref()).into_owned(),
                            value.into_owned(),
                        )
                    })
                    .collect();
                out.push(Element {
                    name: String::from_utf8_lossy(e.name().as_ref()).into_owned(),
                    attrs,
                });
            }
            Event::Comment(_) | Event::PI(_) | Event::Decl(_) | Event::DocType(_) => {
                panic!("the SVG has a comment, a declaration or a doctype: {svg}");
            }
            _ => {}
        }
    }
    out
}

fn allowed(name: &str, value: &str, number: usize) -> bool {
    if name == "tabindex" {
        return value == "0";
    }
    if name == "id" {
        return value.starts_with(&format!("d{number}-"));
    }
    ATTRIBUTES.contains(&name)
        || ["fill", "stroke", "font-"]
            .iter()
            .any(|p| name.starts_with(p))
}

/// The pages of all diagram fixtures: `diagram.md`, `diagram_hostile.md` and the spike files.
fn pages() -> Vec<(String, String)> {
    let mut pages = vec![
        ("diagram.md".to_owned(), render(DIAGRAMS).html),
        ("diagram_hostile.md".to_owned(), render(HOSTILE).html),
    ];
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/diagram_spike");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("the spike folder")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "mmd"))
        .collect();
    files.sort();
    assert_eq!(files.len(), 6);
    for file in files {
        let source = std::fs::read_to_string(&file).expect("a readable fixture");
        let name = file.display().to_string();
        pages.push((name, render(&format!("```mermaid\n{source}```\n")).html));
    }
    pages
}

#[test]
fn hostile_labels_links_and_init_do_not_reach_the_page() {
    let doc = render(HOSTILE);
    let svgs = svgs(&doc.html);
    assert_eq!(svgs.len(), 6, "each hostile diagram renders");
    for svg in &svgs {
        for tag in [
            "<script",
            "<style",
            "<foreignObject",
            "<img",
            "<a ",
            "<div",
            "<b ",
        ] {
            assert!(!svg.contains(tag), "{tag} in {svg}");
        }
        for e in elements(svg) {
            assert!(
                !["script", "style", "foreignObject", "a", "image", "use"]
                    .contains(&e.name.as_str()),
                "element {}",
                e.name
            );
            for (name, value) in &e.attrs {
                let lower = name.to_ascii_lowercase();
                assert!(!lower.starts_with("on"), "{name} on {}", e.name);
                assert!(!lower.contains("href"), "{name} on {}", e.name);
                assert_ne!(lower, "style", "style on {}", e.name);
                if name == "data-q" {
                    continue;
                }
                assert!(!value.contains("evil.example"), "{name}=\"{value}\"");
                assert!(!value.contains("javascript:"), "{name}=\"{value}\"");
                for (i, _) in value.match_indices("url(") {
                    assert!(
                        value[i..].starts_with("url(#d"),
                        "external url in {name}=\"{value}\""
                    );
                }
            }
        }
    }
    // The labels show as text.
    let all = svgs.concat();
    assert!(all.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(all.contains("&lt;/text&gt;&lt;script&gt;alert(10)&lt;/script&gt;"));
    assert!(all.contains("Safe &amp; sound"));
    // The page fonts win over `%%{init}%%`.
    for font in svgs.iter().flat_map(|s| elements(s)).flat_map(|e| e.attrs) {
        if font.0 == "font-family" {
            assert!(font.1.starts_with("-apple-system, "), "{}", font.1);
        }
    }
}

/// The fill and the stroke of the first shape in the node group of `id`.
fn paint(svg: &str, id: &str) -> (String, String) {
    let list = elements(svg);
    let end = format!("/node:{id}");
    let group = list
        .iter()
        .position(|e| {
            e.name == "g"
                && e.attrs
                    .iter()
                    .any(|(n, v)| n == "data-at" && v.ends_with(&end))
        })
        .unwrap_or_else(|| panic!("no node {id} in {svg}"));
    let get = |name: &str| {
        list[group + 1]
            .attrs
            .iter()
            .find(|(n, _)| n == name)
            .map_or_else(String::new, |(_, v)| v.clone())
    };
    (get("fill"), get("stroke"))
}

#[test]
fn a_checked_author_color_wins_and_a_failed_one_leaves_the_scheme_color() {
    let html = render(HOSTILE).html;
    let svgs = svgs(&html);
    let (flow, colors) = (svgs[0], svgs[3]);
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(paint(flow, "A"), pair("var(--dg-bf)", "#f00"));
    assert_eq!(paint(flow, "B"), pair("var(--dg-bf)", "var(--dg-bs)"));
    for id in ["U", "R", "Q", "V", "J", "W", "L"] {
        assert_eq!(
            paint(colors, id),
            pair("var(--dg-bf)", "var(--dg-bs)"),
            "{id}"
        );
    }
    for (id, fill) in [
        ("H", "#12ab34"),
        ("G", "rgb(10, 20, 30)"),
        ("S", "hsl(200, 50%, 40%)"),
        ("N", "teal"),
    ] {
        assert_eq!(paint(colors, id), pair(fill, "var(--dg-bs)"), "{id}");
    }
    for bad in [
        "url(http",
        "red;x",
        "&lt;script",
        "javascript:",
        "notacolor",
        "1 1 1 1",
    ] {
        assert!(!colors.contains(bad), "{bad} in {colors}");
    }
}

#[test]
fn every_element_and_attribute_is_on_the_allow_list() {
    let mut checked = 0;
    for (name, html) in pages() {
        let svgs = svgs(&html);
        assert!(!svgs.is_empty(), "{name} has no diagram");
        for (i, svg) in svgs.iter().enumerate() {
            for e in elements(svg) {
                checked += 1;
                assert!(
                    ELEMENTS.contains(&e.name.as_str()),
                    "{name}: element {} is not on the allow-list",
                    e.name
                );
                for (attr, value) in &e.attrs {
                    assert!(
                        allowed(attr, value, i + 1),
                        "{name}: attribute {attr}=\"{value}\" on {} is not on the allow-list",
                        e.name
                    );
                }
            }
        }
    }
    assert!(checked > 100, "only {checked} elements checked");
}

#[test]
fn a_hostile_timeline_and_gantt_do_not_reach_the_page() {
    let html = render(HOSTILE).html;
    let pictures = svgs(&html);
    assert_eq!(pictures.len(), 6);
    for (i, picture) in pictures[4..].iter().enumerate() {
        assert!(picture.contains("&lt;script&gt;"));
        assert!(!picture.contains("evil.example"));
        for e in elements(picture) {
            assert!(ELEMENTS.contains(&e.name.as_str()));
            for (name, value) in e.attrs {
                assert!(allowed(&name, &value, i + 5));
            }
        }
    }
}

//! Tests for the render of Mermaid blocks: addresses, ids, theme, fallback and no files.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use nitpickrs::diagram;
use nitpickrs::markdown::{Document, render};

const FIXTURE: &str = include_str!("fixtures/diagram.md");
/// Tells the child process of the no-file test to render.
const CHILD_VAR: &str = "NITPICKRS_DIAGRAM_NO_FILES";
/// The child process prints this line after the render.
const CHILD_DONE: &str = "nitpickrs-diagram-child-done";

fn ats(doc: &Document) -> Vec<&str> {
    doc.blocks.iter().map(|b| b.at.as_str()).collect()
}

fn text<'a>(doc: &'a Document, at: &str) -> &'a str {
    doc.blocks.iter().find(|b| b.at == at).map_or_else(
        || panic!("no block {at} in {:?}", ats(doc)),
        |b| b.text.as_str(),
    )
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

/// The values of one attribute in a piece of markup, in order.
fn values<'a>(markup: &'a str, name: &str) -> Vec<&'a str> {
    let key = format!(" {name}=\"");
    markup
        .match_indices(&key)
        .map(|(i, _)| {
            let start = i + key.len();
            let end = markup[start..].find('"').expect("a closed value") + start;
            &markup[start..end]
        })
        .collect()
}

fn spike(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/diagram_spike")
        .join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn all_three_types_give_each_node_and_edge_an_address() {
    let doc = render(FIXTURE);
    assert_eq!(
        ats(&doc),
        [
            "h1:Diagrams",
            "h1:Diagrams/p1",
            "h2:Design",
            "h2:Design/diagram1",
            "h2:Design/diagram1/node:API",
            "h2:Design/diagram1/node:Cache",
            "h2:Design/diagram1/node:DB",
            "h2:Design/diagram1/edge:API->Cache",
            "h2:Design/diagram1/edge:API->DB",
            "h2:Design/diagram1/edge:API->Cache#2",
            "h2:Design/diagram1/edge:Cache->DB",
            "h2:Review flow",
            "h2:Review flow/diagram1",
            "h2:Review flow/diagram1/node:Agent",
            "h2:Review flow/diagram1/node:Nitpick",
            "h2:Review flow/diagram1/edge:Agent->Nitpick",
            "h2:Review flow/diagram1/edge:Nitpick->Agent",
            "h2:Review flow/diagram1/edge:Agent->Nitpick#2",
            "h2:States",
            "h2:States/diagram1",
            "h2:States/diagram1/node:Waiting",
            "h2:States/diagram1/node:Open",
            "h2:States/diagram1/edge:[*]->Waiting",
            "h2:States/diagram1/edge:Waiting->Open",
            "h2:States/diagram1/edge:Open->[*]",
        ]
    );
    // The quote of a node is its label; an edge has its label or `<from> -> <to>`.
    // The whole diagram has its source as text.
    assert_eq!(
        text(&doc, "h2:Design/diagram1"),
        "flowchart LR API[API server] --> Cache[(Cache)] API --> DB[Database] API --> Cache Cache -->|miss| DB"
    );
    assert_eq!(text(&doc, "h2:Design/diagram1/node:API"), "API server");
    assert_eq!(
        text(&doc, "h2:Design/diagram1/edge:API->Cache#2"),
        "API server -> Cache"
    );
    assert_eq!(text(&doc, "h2:Design/diagram1/edge:Cache->DB"), "miss");
    assert_eq!(
        text(&doc, "h2:Review flow/diagram1/node:Nitpick"),
        "nitpickrs"
    );
    assert_eq!(
        text(&doc, "h2:Review flow/diagram1/edge:Agent->Nitpick#2"),
        "review again"
    );
    assert_eq!(
        text(&doc, "h2:States/diagram1/edge:[*]->Waiting"),
        "[*] -> Waiting"
    );
    assert_eq!(
        text(&doc, "h2:States/diagram1/edge:Open->[*]"),
        "Open -> [*]"
    );
    // `[*]` gets no node address.
    assert!(!ats(&doc).iter().any(|at| at.contains("node:[*]")));

    let svgs = svgs(&doc.html);
    assert_eq!(svgs.len(), 3);
    for b in doc.blocks.iter().filter(|b| b.at.contains("/diagram1/")) {
        let at = b.at.replace('>', "&gt;");
        let q = b.text.replace('>', "&gt;");
        let mark = format!(" data-at=\"{at}\" data-q=\"{q}\"");
        assert!(
            svgs.iter().any(|svg| svg.contains(&mark)),
            "no element with{mark}"
        );
    }
    for at in [
        "h2:Design/diagram1",
        "h2:Review flow/diagram1",
        "h2:States/diagram1",
    ] {
        // The quote is the first 80 characters of the source.
        let q: String = text(&doc, at).chars().take(80).collect();
        let q = q.replace('>', "&gt;");
        assert!(doc.html.contains(&format!(
            "<div class=\"code-block diagram-block\" data-at=\"{at}\" data-q=\"{q}\" tabindex=\"0\">\
             <span class=\"diagram-lang\">mermaid</span><svg "
        )));
    }
}

#[test]
fn two_diagrams_share_no_id() {
    let doc = render(FIXTURE);
    let mut all = BTreeSet::new();
    for (n, svg) in svgs(&doc.html).into_iter().enumerate() {
        let prefix = format!("d{}-", n + 1);
        let ids = values(svg, "id");
        assert_ne!(ids.len(), 0, "diagram {} has no id", n + 1);
        for id in &ids {
            assert!(id.starts_with(&prefix), "id {id} has no prefix {prefix}");
            assert!(all.insert((*id).to_owned()), "id {id} is used twice");
        }
        // Each url(#...) points to an id of the same diagram.
        for (i, _) in svg.match_indices("url(") {
            let rest = &svg[i + "url(".len()..];
            let target = &rest[..rest.find(')').expect("a closed url")];
            let id = target.strip_prefix('#').expect("a local url");
            assert!(ids.contains(&id), "url(#{id}) points to no id");
        }
    }
}

#[test]
fn each_edge_has_a_wide_transparent_path_before_the_visible_one() {
    let doc = render(FIXTURE);
    let mut edges = 0;
    for svg in svgs(&doc.html) {
        for (i, _) in svg.match_indices("<g class=\"edge\" ") {
            edges += 1;
            let group = &svg[i..i + svg[i..].find("</g>").expect("a closed group")];
            let paths: Vec<&str> = group.split("<path ").skip(1).collect();
            assert_eq!(paths.len(), 2, "{group}");
            assert!(
                paths[0].contains("fill=\"none\" stroke=\"transparent\" stroke-width=\"12\""),
                "{group}"
            );
            assert!(paths[1].contains("class=\"edgePath\""), "{group}");
            assert!(!paths[1].contains("stroke=\"transparent\""), "{group}");
            assert_eq!(
                values(&format!(" {}", paths[0]), "d"),
                values(&format!(" {}", paths[1]), "d")
            );
        }
    }
    assert_eq!(edges, 10);
}

#[test]
fn init_does_not_change_the_theme_or_the_fonts() {
    let source = "flowchart LR\n    A[Start] -->|go| B[(Store)]\n";
    let init = concat!(
        "%%{init: {\"theme\": \"forest\", \"fontFamily\": \"Comic Sans MS\", ",
        "\"themeVariables\": {\"primaryColor\": \"#ff0000\", \"lineColor\": \"#00ff00\", ",
        "\"fontFamily\": \"Papyrus\", \"fontSize\": \"30px\"}}}%%\n"
    );
    let plain = diagram::render(source, "d", 1).expect("plain renders");
    let themed = diagram::render(&format!("{init}{source}"), "d", 1).expect("themed renders");
    for name in ["fill", "stroke", "font-family", "font-size"] {
        let a: BTreeSet<&str> = values(&plain.svg, name).into_iter().collect();
        let b: BTreeSet<&str> = values(&themed.svg, name).into_iter().collect();
        assert_eq!(a, b, "{name}");
    }
    assert_eq!(plain.svg, themed.svg);
    let colors: BTreeSet<&str> = values(&plain.svg, "fill").into_iter().collect();
    // The rectangle is blue and the cylinder is green.
    for color in [
        "var(--dg-pg)",
        "var(--dg-bf)",
        "var(--dg-gf)",
        "var(--dg-ln)",
        "var(--dg-tx)",
        "var(--dg-lt)",
        "var(--dg-lf)",
    ] {
        assert!(colors.contains(color), "no fill {color} in {colors:?}");
    }
    let strokes = values(&plain.svg, "stroke");
    assert!(strokes.contains(&"var(--dg-bs)") && strokes.contains(&"var(--dg-gs)"));
    for font in values(&plain.svg, "font-family") {
        assert!(
            font.starts_with("-apple-system, BlinkMacSystemFont"),
            "{font}"
        );
    }
}

/// The page gives each `--dg-` name a dark and a light value, so the diagram follows the theme.
#[test]
fn each_fill_and_stroke_is_a_theme_variable_and_no_hex_color() {
    let mut svgs_of_all: Vec<String> = svgs(&render(FIXTURE).html)
        .into_iter()
        .map(str::to_owned)
        .collect();
    for kind in ["flowchart", "sequence", "state"] {
        let source = spike(&format!("{kind}.mmd"));
        let d = diagram::render(&source, "d", 1).unwrap_or_else(|e| panic!("{kind}: {e:?}"));
        svgs_of_all.push(d.svg);
    }
    let mut used = BTreeSet::new();
    for svg in &svgs_of_all {
        // Also no hex color in a style, a line or a text.
        for (at, _) in svg.match_indices('#') {
            let rest = &svg[at + 1..];
            let digits = rest.chars().take_while(char::is_ascii_hexdigit).count();
            let ends = !rest[digits..].starts_with(|c: char| c.is_ascii_alphanumeric());
            assert!(
                !([3, 4, 6, 8].contains(&digits) && ends),
                "hex color: {}",
                svg.get(at.saturating_sub(20)..at + 10).unwrap_or_default()
            );
        }
        for name in ["fill", "stroke"] {
            for value in values(svg, name) {
                assert!(!value.contains('#'), "hex color in {name}=\"{value}\"");
                if value.starts_with("var(") {
                    assert!(value.starts_with("var(--dg-"), "{name}=\"{value}\"");
                    used.insert(value.to_owned());
                } else {
                    assert!(
                        ["none", "transparent", "currentColor"].contains(&value),
                        "{name}=\"{value}\""
                    );
                }
            }
        }
    }
    for name in ["pg", "bf", "bs", "ns", "ln", "tx", "lt", "lf"] {
        assert!(used.contains(&format!("var(--dg-{name})")), "{used:?}");
    }
}

#[test]
fn an_edit_keeps_the_addresses_of_unchanged_nodes_and_edges() {
    let expected = spike("expected.txt");
    for kind in ["flowchart", "sequence", "state"] {
        let kept = expected
            .lines()
            .find_map(|l| l.strip_prefix(&format!("kept {kind}: ")))
            .unwrap_or_else(|| panic!("no kept line for {kind}"));
        let items = |file: &str| -> BTreeMap<String, String> {
            diagram::render(&spike(file), "d", 1)
                .unwrap_or_else(|e| panic!("{file}: {e}"))
                .items
                .into_iter()
                .map(|i| (i.at, i.text))
                .collect()
        };
        let (before, after) = (
            items(&format!("{kind}.mmd")),
            items(&format!("{kind}.edited.mmd")),
        );
        for key in kept.split_whitespace() {
            let at = format!("d/{key}");
            assert!(before.contains_key(&at), "{kind}: {at} not in {before:?}");
            assert!(after.contains_key(&at), "{kind}: {at} lost after the edit");
            if key.starts_with("node:") {
                assert_eq!(before[&at], after[&at], "{kind}: label of {at}");
            }
        }
    }
}

#[test]
fn a_diagram_that_does_not_render_is_a_numbered_code_block() {
    let page = |diagram: &str| {
        format!(
            "## Setup\n\n```sh\nmake\n```\n\n```mermaid\n{diagram}```\n\n\
             ```mermaid\npie title Pets\n    \"Dogs\" : 3\n    \"Cats\" : 2\n```\n\n\
             ```rust\nfn main() {{}}\n```\n"
        )
    };
    let broken = render(&page("flowchart TD\n    A -->\n"));
    let good = render(&page("flowchart TD\n    A --> B\n"));
    assert_eq!(
        ats(&broken),
        [
            "h2:Setup",
            "h2:Setup/code1",
            "h2:Setup/diagram1",
            "h2:Setup/diagram2",
            "h2:Setup/code2",
        ]
    );
    // A rendered diagram does not change the numbers of the code blocks.
    let codes = |doc: &Document| -> Vec<String> {
        ats(doc)
            .into_iter()
            .filter(|at| at.contains("/code"))
            .map(String::from)
            .collect()
    };
    assert_eq!(codes(&good), codes(&broken));
    assert!(ats(&good).contains(&"h2:Setup/diagram1/node:A"));
    for at in ["h2:Setup/diagram1", "h2:Setup/diagram2"] {
        assert!(
            broken
                .html
                .contains(&format!("<pre data-at=\"{at}\" data-q=\"")),
            "{at} is no code block"
        );
    }
    assert!(
        broken
            .html
            .contains("<code><span class=\"code-line\">flowchart TD\n</span>"),
        "no line numbers"
    );
    assert!(broken.html.contains("pie title Pets"));
    assert!(!broken.html.contains("<svg width="));
    assert_eq!(svgs(&good.html).len(), 1);
}

#[test]
fn a_mermaid_block_before_the_first_heading_is_diagram1() {
    let doc = render("```mermaid\nflowchart TD\n    A --> B\n```\n\n# Title\n");
    assert_eq!(&ats(&doc)[..2], ["diagram1", "diagram1/node:A"]);
}

#[path = "diagram/files.rs"]
mod files;

const TIMELINE: &str = include_str!("fixtures/diagram_timeline.md");
const GANTT: &str = include_str!("fixtures/diagram_gantt.md");

#[test]
fn timeline_and_gantt_render_to_an_svg() {
    for md in [TIMELINE, GANTT] {
        let html = render(md).html;
        assert_eq!(svgs(&html).len(), 1);
        assert!(html.contains(r#"class="node" tabindex="0" data-at="#));
    }
}
#[test]
fn timeline_and_gantt_have_only_theme_variables_as_colors() {
    for md in [TIMELINE, GANTT] {
        for name in ["fill", "stroke"] {
            for v in values(&render(md).html, name) {
                assert!(v.starts_with("var(--dg-"), "{v}");
            }
        }
    }
}
#[test]
fn each_gantt_task_has_the_address_of_its_id() {
    let doc = render(GANTT);
    for (id, q) in [
        ("plan", "Plan"),
        ("gantt_1", "Review"),
        ("code", "Implementation"),
        ("gantt_3", "Ship"),
    ] {
        assert_eq!(text(&doc, &format!("diagram1/node:{id}")), q);
    }
}
#[test]
fn each_timeline_period_has_its_own_address() {
    let doc = render(TIMELINE);
    assert_eq!(
        text(&doc, "diagram1/node:1:Week 1"),
        "Week 1 Collect feedback Choose scope"
    );
    for n in 1..=6 {
        assert!(text(&doc, &format!("diagram1/node:{n}:Week {n}")).starts_with("Week "));
    }
}
#[test]
fn gantt_marks_sit_on_the_right_element() {
    let doc = render(&GANTT.replace("2026-12-01", "2026-12-12"));
    for (id, label) in [("gantt_1", "Review"), ("code", "Implementation")] {
        let group = doc
            .html
            .split_once(&format!(
                "data-at=\"diagram1/node:{id}\" data-q=\"{label}\""
            ))
            .unwrap()
            .1
            .split("</g>")
            .next()
            .unwrap();
        assert!(group.contains("<rect") && group.contains(&format!(">{label}</text>")));
    }
}
#[test]
fn timeline_and_gantt_have_no_edge_items() {
    for md in [TIMELINE, GANTT] {
        let d = render(md);
        assert!(!d.html.contains("/edge:") && ats(&d).iter().all(|a| !a.contains("/edge:")));
    }
}
#[test]
fn timeline_and_gantt_labels_stay_inside_the_picture() {
    for md in [TIMELINE, GANTT] {
        let d = render(md);
        let view = values(&d.html, "viewBox")[0]
            .split_whitespace()
            .map(|n| n.parse::<usize>().unwrap())
            .collect::<Vec<_>>();
        for label in d.html.split("<text ").skip(1) {
            let (attrs, rest) = label.split_once('>').unwrap();
            let x = values(&format!(" {attrs}"), "x")[0]
                .parse::<usize>()
                .unwrap();
            let y = values(attrs, "y")[0].parse::<usize>().unwrap();
            assert!(x + rest.split('<').next().unwrap().len() * 8 <= view[2] && y + 4 <= view[3]);
        }
    }
}
#[test]
fn a_class_a_pie_and_a_broken_timeline_or_gantt_are_numbered_code_blocks() {
    let mut md = String::new();
    for kind in ["classDiagram", "pie", "timeline", "gantt"] {
        use std::fmt::Write as _;
        write!(md, "```mermaid\n{kind}\n```\n").unwrap();
    }
    let doc = render(&md);
    assert_eq!(ats(&doc), ["diagram1", "diagram2", "diagram3", "diagram4"]);
    assert_eq!(doc.html.matches("<pre").count(), 4);
}

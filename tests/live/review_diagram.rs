//! Live tests of notes on a Mermaid diagram in the `review` page. The scenario mode `diagramNotes`
//! of `review_scenario.js` clicks nodes, an edge label, a dot and the free area of the diagram
//! by script. It measures the dots and the computed colors, and it sends its report as the text
//! of the last note. A failed step becomes a note `scenario error: ...`.
//!
//! Each test runs the whole scenario and checks 1 topic, so a failed topic does not hide the
//! result of the others.

use serde_json::{Value, json};

use super::assert_no_session_left;
use super::harness::{Live, fixture_path};
use super::review::{assert_closed, assert_note, notes, output};

const FIXTURE: &str = "live-diagram-notes.md";
const EARLIER: &str = "live-diagram-notes.json";
const FLOW: &str = "h2:Flow/diagram1";

/// The colors of `docs/design/review-diagram.html` in 1 theme, as the page computes them.
pub struct Colors {
    /// The fill and the stroke of a plain rectangle node: blue.
    pub plain: (&'static str, &'static str),
    /// The fill and the stroke of a plain cylinder node: green.
    pub cylinder: (&'static str, &'static str),
    /// The fill and the stroke of a node under the pointer.
    pub hover: (&'static str, &'static str),
    /// The color of a dot and of the open node.
    pub accent: &'static str,
}

/// The dark colors of a diagram.
pub const DARK: Colors = Colors {
    plain: ("rgb(21, 36, 58)", "rgb(77, 143, 224)"),
    cylinder: ("rgb(20, 48, 31)", "rgb(76, 194, 103)"),
    hover: ("rgb(44, 44, 46)", "rgb(136, 136, 139)"),
    accent: "rgb(86, 197, 199)",
};

/// The light colors of a diagram.
pub const LIGHT: Colors = Colors {
    plain: ("rgb(232, 241, 253)", "rgb(74, 134, 216)"),
    cylinder: ("rgb(230, 245, 234)", "rgb(63, 154, 90)"),
    hover: ("rgb(232, 232, 237)", "rgb(142, 142, 147)"),
    accent: "rgb(0, 119, 125)",
};

/// The fill and the stroke of the node with author colors in both themes:
/// `classDef hot fill:#ffd166,stroke:#b5651d` in `tests/fixtures/live-diagram-theme.md`.
pub const AUTHOR: (&str, &str) = ("rgb(255, 209, 102)", "rgb(181, 101, 29)");

/// The colors of the theme that the page reports. The page follows the system theme.
fn theme(report: &Value) -> &'static Colors {
    match report["dark"].as_bool() {
        Some(true) => &DARK,
        Some(false) => &LIGHT,
        None => panic!("the report has no theme: {report}"),
    }
}

/// The 4 sent notes and the report of the scenario.
struct Run {
    notes: Vec<Value>,
    report: Value,
    stdout: String,
}

/// Runs the scenario `diagram` with the earlier notes, and checks that the page closes.
fn run() -> Run {
    let mut live = Live::new();
    let session = live.new_session();
    let earlier = fixture_path(EARLIER);
    let a = live.run(
        "review",
        &session,
        FIXTURE,
        Some("diagramNotes"),
        &["--timeout", "40", "--notes", &earlier],
    );
    let out = output(&a, 0, "reviewed");
    let n = notes(&out).to_vec();
    assert_eq!(n.len(), 4, "wrong notes: {}", a.stdout);
    let report: Value = serde_json::from_str(n[3]["note"].as_str().unwrap_or_default())
        .unwrap_or_else(|_| panic!("the last note is no report: {}", n[3]));
    eprintln!("live: {report}");
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
    Run {
        notes: n,
        report,
        stdout: a.stdout,
    }
}

/// The colors of a plain node or a node under the pointer.
fn node_colors((fill, stroke): (&str, &str)) -> Value {
    json!({ "fill": fill, "stroke": stroke, "strokeWidth": "1px" })
}

/// A dot is a circle with a radius of 4 px in the accent color.
fn assert_dot(dot: &Value, what: &str, r: &Value) {
    assert_eq!(
        dot,
        &json!({ "fill": theme(r).accent, "r": 4 }),
        "no dot or a wrong dot at the {what}: {r}"
    );
}

#[test]
#[ignore = "needs a running agterm"]
fn review_diagram_notes_on_nodes_and_edges_have_the_label_as_quote_and_a_dot() {
    let Run {
        notes: n,
        report: r,
        stdout,
    } = run();
    // The edge note stays queued. The node note is removed and queued again, so it comes later.
    assert_note(&n[0], &format!("{FLOW}/edge:Review->Fix"), "notes");
    assert_eq!(n[0]["note"], "edge note");
    assert_note(&n[1], &format!("{FLOW}/node:Review"), "Review plan");
    assert_eq!(n[1]["note"], "node note");
    assert_eq!(
        n[2]["at"], FLOW,
        "the free area is not the whole diagram: {stdout}"
    );
    assert_eq!(n[2]["note"], "whole note");
    assert_note(&n[3], &format!("{FLOW}/node:Draft"), "Write plan");

    // The earlier notes stand below the diagram, with the label as the quote. The 4th is on the
    // whole diagram; the test of the free area checks it.
    let asides = r["asides"].as_array().map_or(&[][..], Vec::as_slice);
    assert_eq!(
        asides.len(),
        4,
        "wrong earlier notes below the diagram: {r}"
    );
    assert_eq!(
        asides[..3],
        [
            json!({ "q": "Write plan", "badge": null }),
            json!({ "q": "Fix the plan", "badge": "text changed" }),
            json!({ "q": "Fix plan -> Review plan", "badge": null }),
        ],
        "wrong earlier notes at the nodes and the edge: {r}"
    );
    assert_eq!(r["dotsStart"], 0, "an earlier note gives a dot: {r}");
    assert_eq!(r["notedStart"], 0, "an earlier note marks a block: {r}");
    assert_eq!(r["dotsOpen"], 0, "an open card gives a dot: {r}");

    // The queue rows and the dots of a node and an edge.
    assert_eq!(
        r["rows"],
        json!([["Flow", "Review plan"], ["Flow", "notes"]]),
        "wrong queue rows: {r}"
    );
    assert_eq!(r["dots"], 2, "wrong number of dots: {r}");
    assert_dot(&r["nodeDot"], "top right corner of the node", &r);
    assert_dot(&r["edgeDot"], "middle of the edge", &r);

    // Remove of the node note.
    assert_eq!(r["removed"]["dots"], 1, "wrong dots after Remove: {r}");
    assert!(
        r["removed"]["node"].is_null(),
        "the node dot stays after Remove: {r}"
    );
    assert_dot(&r["removed"]["edge"], "edge after Remove", &r);

    // A click on a dot acts as a click on its edge.
    assert_eq!(
        r["dotClick"],
        json!({ "quote": "notes", "note": "edge note" }),
        "a click on the dot does not open its edge: {r}"
    );

    // The whole diagram: the line of the section, no dot.
    assert_eq!(
        r["wholeNoted"], true,
        "the whole diagram is not marked: {r}"
    );
    assert_eq!(
        r["dotsWhole"], 2,
        "a note on the whole diagram gives a dot: {r}"
    );
}

#[test]
#[ignore = "needs a running agterm"]
fn review_diagram_node_colors_match_the_design() {
    let r = run().report;
    let c = theme(&r);
    eprintln!(
        "live: the page runs in the {} theme",
        if std::ptr::eq(c, &DARK) {
            "dark"
        } else {
            "light"
        }
    );
    let plain = node_colors(c.plain);
    assert_eq!(r["plain"], plain, "wrong colors of a plain node: {r}");
    assert_eq!(
        r["hover"],
        node_colors(c.hover),
        "wrong colors of a node under the pointer: {r}"
    );
    assert_eq!(r["afterHover"], plain, "the hover stays: {r}");
    assert_eq!(
        r["open"],
        json!({ "fill": c.plain.0, "stroke": c.accent, "strokeWidth": "1.5px" }),
        "wrong colors of the node of the open card: {r}"
    );
    assert_eq!(r["afterOpen"], plain, "the accent stays after Cancel: {r}");
}

#[test]
#[ignore = "needs a running agterm"]
fn review_diagram_whole_diagram_quotes_the_start_of_the_source() {
    let Run {
        notes: n,
        report: r,
        ..
    } = run();
    let whole = n[2]["quote"].as_str().unwrap_or_default();
    assert!(
        whole.starts_with("flowchart TD Draft[Write plan]"),
        "the whole diagram does not quote its source: {}",
        n[2]
    );
    assert_eq!(
        r["freeQuote"], n[2]["quote"],
        "wrong quote of the free area: {r}"
    );
    // An earlier note on the whole diagram finds its quote in the source.
    assert_eq!(
        r["asides"][3],
        json!({ "q": "flowchart TD", "badge": null }),
        "the earlier note on the whole diagram has a wrong badge: {r}"
    );
}

#[test]
#[ignore = "needs a running agterm"]
fn a_click_on_each_schedule_adds_a_dot_and_sends_the_quote() {
    let mut live = Live::new();
    let session = live.new_session();
    let result = live.run(
        "review",
        &session,
        "live-diagram.md",
        Some("schedule"),
        &["--timeout", "30"],
    );
    let out = output(&result, 0, "reviewed");
    let n = notes(&out);
    assert_eq!(n.len(), 2);
    assert_note(
        &n[0],
        "h2:Schedule/diagram1/node:1:Week 1",
        "Week 1 Collect feedback Choose scope",
    );
    assert_note(&n[1], "h2:Schedule/diagram2/node:gantt_1", "Review");
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

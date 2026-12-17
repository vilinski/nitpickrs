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
const ACCENT: &str = "rgb(86, 197, 199)";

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

/// The colors of `docs/design/review-diagram.html`: a plain node, a node under the pointer.
fn node_colors(fill: &str, stroke: &str) -> Value {
    json!({ "fill": fill, "stroke": stroke, "strokeWidth": "1px" })
}

fn plain() -> Value {
    node_colors("rgb(35, 35, 37)", "rgb(71, 71, 75)")
}

/// A dot is a circle with a radius of 4 px in the accent color.
fn assert_dot(dot: &Value, what: &str, r: &Value) {
    assert_eq!(
        dot,
        &json!({ "fill": ACCENT, "r": 4 }),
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
    assert_eq!(r["plain"], plain(), "wrong colors of a plain node: {r}");
    assert_eq!(
        r["hover"],
        node_colors("rgb(44, 44, 46)", "rgb(136, 136, 139)"),
        "wrong colors of a node under the pointer: {r}"
    );
    assert_eq!(r["afterHover"], plain(), "the hover stays: {r}");
    assert_eq!(
        r["open"],
        json!({ "fill": "rgb(35, 35, 37)", "stroke": ACCENT, "strokeWidth": "1.5px" }),
        "wrong colors of the node of the open card: {r}"
    );
    assert_eq!(
        r["afterOpen"],
        plain(),
        "the accent stays after Cancel: {r}"
    );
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

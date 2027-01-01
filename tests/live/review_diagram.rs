//! Live tests of messages on a Mermaid diagram in the live review. The scenario modes `diagram` and
//! `schedule` click nodes, an edge, a dot and the whole diagram by script, and they measure the
//! dots and the computed colors.

use serde_json::{Value, json};

use super::assert_no_session_left;
use super::harness::Live;
use super::review::{assert_note, messages, report};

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

fn node_colors((fill, stroke): (&str, &str), width: &str) -> Value {
    json!({ "fill": fill, "stroke": stroke, "strokeWidth": width })
}

#[test]
#[ignore = "needs a running agterm"]
fn messages_on_a_diagram_have_a_dot_the_label_and_the_colors_of_the_design() {
    let mut live = Live::new();
    let session = live.new_session();
    let n = messages(&mut live, &session, "live-diagram-notes.md", "diagram", 4);
    assert_note(&n[0], &format!("{FLOW}/node:Review"), "Review plan", "node");
    assert_note(&n[1], &format!("{FLOW}/edge:Review->Fix"), "notes", "edge");
    assert_eq!(n[2]["at"], FLOW);
    let quote = n[2]["quote"].as_str().unwrap_or_default();
    assert!(
        quote.starts_with("flowchart TD Draft[Write plan]"),
        "{quote}"
    );
    let r = report(&n[3]);
    let c = theme(&r);
    assert_eq!(r["below"], true, "the field is not below the diagram: {r}");
    assert_eq!(r["about"], "“Review plan”", "{r}");
    assert_eq!(r["plain"], node_colors(c.plain, "1px"), "{r}");
    assert_eq!(r["hover"], node_colors(c.hover, "1px"), "{r}");
    assert_eq!(
        r["open"],
        node_colors((c.plain.0, c.accent), "1.5px"),
        "{r}"
    );
    let dot = json!({ "fill": c.accent, "r": 4 });
    assert_eq!((&r["nodeDot"], &r["edgeDot"]), (&dot, &dot), "{r}");
    assert_eq!(r["dotOpensEdge"], true, "{r}");
    live.close_overlay(&session);
    assert_no_session_left(&mut live);
}

#[test]
#[ignore = "needs a running agterm"]
fn a_message_on_each_schedule_has_a_dot_and_the_quote() {
    let mut live = Live::new();
    let session = live.new_session();
    let n = messages(&mut live, &session, "live-diagram.md", "schedule", 2);
    assert_note(
        &n[0],
        "h2:Schedule/diagram1/node:1:Week 1",
        "Week 1 Collect feedback Choose scope",
        "1/node:1:Week 1",
    );
    assert_note(
        &n[1],
        "h2:Schedule/diagram2/node:gantt_1",
        "Review",
        "2/node:gantt_1",
    );
    live.close_overlay(&session);
    assert_no_session_left(&mut live);
}

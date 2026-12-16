//! Live tests of the `review` page: clicks on five kinds of block (card, place, marker, removing a
//! note) and editing a queued note. The scenario `review_scenario.js` (modes `blocks` and `edit`)
//! clicks by script and measures the real layout. The mode `diagram` uses the real hit test of the web view. A failed step becomes a note
//! `scenario error: ...`, which `output` turns into a failed test.

use super::assert_no_session_left;
use super::harness::Live;
use super::review::{LONG, SHORT, assert_closed, assert_note, notes, output};

#[test]
#[ignore = "needs a running agterm"]
fn review_blocks_have_a_card_a_marker_and_a_removable_note() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run(
        "review",
        &session,
        LONG,
        Some("blocks"),
        &["--timeout", "40"],
    );
    let out = output(&a, 0, "reviewed");
    let n = notes(&out);
    // The scenario removed the note of the paragraph: four notes stay, in the order of their clicks.
    assert_eq!(n.len(), 4, "wrong notes: {}", a.stdout);
    let want = [
        ("h2:Rollout", "Rollout"),
        ("h2:Rollout/li1", "Prepare"),
        ("h2:Rollout/tr2", "a 1 x"),
        ("h2:Rollout/code2", "indented code"),
    ];
    for (note, (at, quote)) in n.iter().zip(want) {
        assert_note(note, at, quote);
        assert_eq!(note["note"], format!("note {at}"), "wrong text: {note}");
    }
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

#[test]
#[ignore = "needs a running agterm"]
fn review_edits_a_queued_note_once_and_keeps_its_place() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run(
        "review",
        &session,
        SHORT,
        Some("edit"),
        &["--timeout", "30"],
    );
    let out = output(&a, 0, "reviewed");
    let n = notes(&out);
    assert_eq!(n.len(), 2, "wrong notes: {}", a.stdout);
    assert_note(&n[0], "h2:Rollout/li1", "Prepare");
    assert_eq!(n[0]["note"], "first edited twice");
    assert_note(&n[1], "h2:Rollout/li2", "Switch");
    assert_eq!(n[1]["note"], "second");
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

/// The fixture with 1 diagram: a diamond node and a round node.
const DIAGRAM: &str = "live-diagram.md";

#[test]
#[ignore = "needs a running agterm"]
fn review_picks_a_diagram_node_only_on_its_shape() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run(
        "review",
        &session,
        DIAGRAM,
        Some("diagram"),
        &["--timeout", "30"],
    );
    let out = output(&a, 0, "reviewed");
    let n = notes(&out);
    assert_eq!(n.len(), 2, "wrong notes: {}", a.stdout);
    assert_note(&n[0], "h2:Flow/diagram1/node:A", "Decide");
    assert_note(
        &n[1],
        "h2:Flow/diagram1",
        "flowchart LR A{Decide} --> B((Round))",
    );
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

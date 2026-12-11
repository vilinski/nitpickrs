//! Live tests of the `review` page: clicks on five kinds of block (card, place, marker, removing a
//! note) and editing a queued note. The scenario `review_scenario.js` (modes `blocks` and `edit`)
//! clicks by script and measures the real layout. A failed step becomes a note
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
        ("h2:Rollout/code2", "graph TD A --> B"),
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

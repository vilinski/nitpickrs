//! Live tests of the live review in a real agterm. The scenario script `review_scenario.js` plays
//! the user inside the page, and the test plays the agent: it runs `nitpickrs review` again and
//! again and edits the plan. `review_diagram.rs` has the tests of messages on a diagram.

use std::fs;
use std::time::Duration;

use serde_json::{Value, json};

use super::harness::{Ask, Live, RUN_LIMIT};
use super::{assert_no_session_left, number};

/// The JSON that `nitpickrs` printed. A scenario error fails the test with its reason.
pub fn output(a: &Ask, code: i32, status: &str) -> Value {
    let out: Value = serde_json::from_str(&a.stdout)
        .unwrap_or_else(|e| panic!("stdout is no JSON ({e}): {}\n{}", a.stdout, a.stderr));
    assert!(
        !a.stdout.contains("scenario error"),
        "the scenario failed: {}",
        a.stdout
    );
    assert_eq!(a.code, Some(code), "{}\n{}", a.stdout, a.stderr);
    assert_eq!(out["status"], status, "{}", a.stdout);
    out
}

/// Runs calls until the user sent this number of messages. A repeated message does not count.
pub fn messages(
    live: &mut Live,
    session: &str,
    plan: &str,
    mode: &str,
    count: usize,
) -> Vec<Value> {
    let mut all: Vec<Value> = Vec::new();
    while all.len() < count {
        let a = live.run("review", session, plan, Some(mode), &[]);
        let out = output(&a, 0, "noted");
        let new = out["notes"].as_array().expect("notes").iter();
        all.extend(new.filter(|n| n["again"] != true).cloned());
    }
    all
}

/// The report that the scenario sent as the text of a message.
pub fn report(note: &Value) -> Value {
    let text = note["note"].as_str().unwrap_or_default();
    let report = serde_json::from_str(text).unwrap_or_else(|_| panic!("no report: {note}"));
    eprintln!("live: {report}");
    report
}

pub fn assert_note(n: &Value, at: &str, quote: &str, note: &str) {
    assert_eq!(n, &json!({ "at": at, "quote": quote, "note": note }));
}

pub fn assert_closed(live: &Live, session: &str) {
    assert!(!live.has_overlay(session), "the overlay is still open");
}

#[test]
#[ignore = "needs a running agterm"]
fn a_conversation_on_the_open_page_ends_with_the_approval() {
    const PLAN: &str = "live-talk.md";
    let mut live = Live::new();
    let session = live.new_session();
    let notes = messages(&mut live, &session, PLAN, "talk", 1);
    assert_note(
        &notes[0],
        "h2:Storage/p2",
        "Keep backups for 30 days.",
        "How long?",
    );

    let entry = live.session(&session).expect("the session");
    assert_eq!(number(&entry, "overlayWidth"), 768.0, "{entry}");

    // The agent adds a paragraph above the block and answers below it.
    let path = live.plan(PLAN);
    let source = fs::read_to_string(&path).expect("read the plan");
    let block = "Keep backups for 30 days.\n";
    let answer = "\n<!-- nitpickrs:open -->\n> 💬 You · How long?\n> 🤖 Agent · 3 days.\n<!-- /nitpickrs -->\n";
    let edited = source.replace(block, &format!("A new paragraph.\n\n{block}{answer}"));
    fs::write(&path, &edited).expect("edit the plan");
    let notes = messages(&mut live, &session, PLAN, "talk", 1);
    let r = report(&notes[0]);
    assert_eq!(notes[0]["at"], "h2:Restore/d1");
    assert_eq!(r["below"], true, "the field is not below its block: {r}");
    let now = r["atOnce"].as_str().unwrap_or_default();
    assert!(now.contains("How long?"), "not shown at once: {r}");
    assert_eq!(r["emptied"], true, "{r}");
    assert_eq!(r["answer"], true, "{r}");
    assert_eq!(r["at"], "h2:Storage/p3", "{r}");
    assert_eq!(r["sameField"], true, "the update changed the field: {r}");
    assert_eq!(r["selection"], json!([3, 6]), "{r}");
    assert_eq!(r["expanded"], true, "{r}");
    assert_eq!(r["scrolled"], true, "the page does not scroll: {r}");
    assert!(number(&r, "moved").abs() <= 1.0, "the page jumped: {r}");
    assert_eq!(r["ownBoxes"], 3, "1 field for each discussion: {r}");
    assert_eq!(r["disabled"], "true", "{r}");
    let stop = r["draftStopsApproval"].as_str().unwrap_or_default();
    assert!(stop.contains("not sent"), "{r}");

    // The agent writes the last message and resolves all discussions: the user approves.
    let text = notes[0]["note"].as_str().expect("note");
    let reply = format!("> 💬 You · {text}\n> 🤖 Agent · Done.\n<!-- /nitpickrs -->");
    let resolved = edited.replace(":open", ":resolved");
    let end = resolved.rfind("<!-- /nitpickrs -->").expect("a discussion");
    fs::write(&path, format!("{}{reply}\n", &resolved[..end])).expect("edit the plan");
    let a = live.run("review", &session, PLAN, Some("talk"), &[]);
    output(&a, 0, "reviewed");
    assert_eq!(a.stdout, r#"{"status":"reviewed","notes":[]}"#);
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

#[test]
#[ignore = "needs a running agterm"]
fn each_kind_of_block_has_its_field_below_it() {
    let mut live = Live::new();
    let session = live.new_session();
    let n = messages(&mut live, &session, "review.md", "places", 4);
    assert_note(&n[0], "h2:Rollout/li1", "Prepare", "item");
    assert_note(&n[1], "h2:Rollout/tr2", "a 1 x", "row");
    assert_note(&n[2], "h2:Rollout", "Rollout", "heading");
    assert_eq!(n[3]["at"], "code1");
    assert_eq!(n[3]["note"], "selection");
    live.close_overlay(&session);
    assert_no_session_left(&mut live);
}

#[test]
#[ignore = "needs a running agterm"]
fn escape_closes_the_field_then_asks_then_closes_the_page() {
    let mut live = Live::new();
    let session = live.new_session();
    let run = live.spawn("review", &session, "live-review.md", Some("escape"), &[]);
    live.wait_loaded(&session);
    std::thread::sleep(Duration::from_secs(1));
    let entry = live.session(&session).expect("the session");
    assert_eq!(entry["overlay"], true, "the first Escape closed the page");
    let a = live.wait(run, RUN_LIMIT);
    output(&a, 2, "dismissed");
    assert_eq!(a.stdout, r#"{"status":"dismissed"}"#);
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

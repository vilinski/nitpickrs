//! Live tests of the `review` page. The scenario script `review_scenario.js` clicks blocks,
//! selects text, writes notes and presses buttons inside the page. It reports its measures as
//! the text of a note. A step that goes wrong becomes a note `scenario error: ...`.
//! The tests cover: click and selection, a long document, the deadline, Escape, earlier notes,
//! the end after the idle time (with a queued note and without notes) and typing that keeps
//! the page open past the idle time. The earlier notes include a changed text (badge) and a
//! lost note (list `#orphans`). `review_notes.rs` has the tests of the block kinds, the marker,
//! removing and editing notes.

use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::harness::{Ask, Live, fixture_path};
use super::{assert_fits, assert_no_session_left, assert_panel_width, assert_send_visible, number};

pub const SHORT: &str = "live-review.md";
pub const LONG: &str = "review.md";
/// The scenario waits 4 s between the two Escape keys. The page must stay open for most of it.
const ESCAPE_PAUSE_MIN: Duration = Duration::from_millis(3500);

/// The JSON that `nitpickrs review` printed. A scenario error fails the test with its reason.
pub fn output(a: &Ask, code: i32, status: &str) -> Value {
    let out: Value = serde_json::from_str(&a.stdout)
        .unwrap_or_else(|e| panic!("stdout is no JSON ({e}): {}\n{}", a.stdout, a.stderr));
    for n in out["notes"].as_array().map_or(&[][..], Vec::as_slice) {
        let text = n["note"].as_str().unwrap_or_default();
        assert!(
            !text.starts_with("scenario error"),
            "the scenario failed: {text}"
        );
    }
    assert_eq!(
        a.code,
        Some(code),
        "stdout: {}\nstderr: {}",
        a.stdout,
        a.stderr
    );
    assert_eq!(out["status"], status, "{}", a.stdout);
    out
}

pub fn notes(out: &Value) -> &[Value] {
    out["notes"].as_array().map_or(&[][..], Vec::as_slice)
}

/// The report that the scenario wrote as the text of a note.
fn report(note: &Value) -> Value {
    let text = note["note"].as_str().unwrap_or_default();
    serde_json::from_str(text).unwrap_or_else(|_| panic!("the note is no report: {note}"))
}

pub fn assert_note(n: &Value, at: &str, quote: &str) {
    assert_eq!(n["at"], at, "wrong block: {n}");
    assert_eq!(n["quote"], quote, "wrong quote: {n}");
}

pub fn assert_closed(live: &Live, session: &str) {
    assert!(
        !live.has_overlay(session),
        "the overlay is still open after the answer"
    );
}

#[test]
#[ignore = "needs a running agterm"]
fn review_fits_and_collects_a_click_and_a_selection() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run(
        "review",
        &session,
        SHORT,
        Some("notes"),
        &["--timeout", "30"],
    );
    let out = output(&a, 0, "reviewed");
    let n = notes(&out);
    assert_eq!(n.len(), 2, "wrong notes: {}", a.stdout);
    assert_note(&n[0], "h2:Rollout/li1", "Prepare");
    let first = report(&n[0]);
    eprintln!("live: {first}");
    assert_fits(&first);
    assert_panel_width(&first);
    assert_note(&n[1], "h2:Rollout/p1", "switch DNS");
    assert_eq!(n[1]["note"], "second note");
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

/// `M:SS left`, for example `0:20 left`.
fn is_time_left(text: &str) -> bool {
    let Some((m, rest)) = text.split_once(':') else {
        return false;
    };
    let Some(s) = rest.strip_suffix(" left") else {
        return false;
    };
    !m.is_empty()
        && m.bytes().all(|b| b.is_ascii_digit())
        && s.len() == 2
        && s.bytes().all(|b| b.is_ascii_digit())
}

#[test]
#[ignore = "needs a running agterm"]
fn review_shows_the_count_the_time_the_section_button_and_the_line() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run(
        "review",
        &session,
        SHORT,
        Some("look"),
        &["--timeout", "30"],
    );
    let out = output(&a, 0, "reviewed");
    let n = notes(&out);
    assert_eq!(n.len(), 2, "wrong notes: {}", a.stdout);
    // The button of the section `Rollout` opens the card of the heading.
    assert_note(&n[0], "h2:Rollout", "Rollout");
    assert_eq!(n[0]["note"], "note for the heading");
    // A selection from the first to the second code line: no line numbers in the quote.
    assert_note(&n[1], "h2:Rollout/code1", "dig example.com dig example.org");
    let r = report(&n[1]);
    eprintln!("live: {r}");
    assert_fits(&r);
    assert_panel_width(&r);
    assert_eq!(r["countStart"], "0 notes", "{r}");
    assert_eq!(r["countdownShown"], true, "the time is not visible: {r}");
    let left = r["countdownText"].as_str().unwrap_or_default();
    assert!(is_time_left(left), "the time left is `{left}`: {r}");
    assert!(
        number(&r, "buttonWidth") > 10.0,
        "the button of the section has no size: {r}"
    );
    assert_eq!(r["cardQuote"], "Rollout", "{r}");
    assert_eq!(r["countAfterAdd"], "1 note", "{r}");
    // The line of the section: the `::before` has content only after the first note.
    let none = |v: &Value| matches!(v.as_str(), Some("none" | "normal"));
    assert!(none(&r["lineBefore"]), "a line before any note: {r}");
    assert!(!none(&r["lineAfter"]), "no line after a note: {r}");
    assert_eq!(r["rowLabel"], "Rollout", "{r}");
    assert_eq!(
        r["rowHasQuote"], false,
        "the quote is the name of the section: {r}"
    );
    assert!(
        !r["selectionText"]
            .as_str()
            .unwrap_or_default()
            .contains(['1', '2']),
        "a line number is in the selection: {r}"
    );
    assert_eq!(r["codeQuote"], "dig example.com dig example.org", "{r}");
    assert_eq!(r["countStarted"], "2 notes", "a started note counts: {r}");
    assert_eq!(r["sendLabel"], "Send 2 notes", "{r}");
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

#[test]
#[ignore = "needs a running agterm"]
fn review_keeps_the_bottom_bar_visible_in_a_long_document() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run("review", &session, LONG, Some("long"), &["--timeout", "40"]);
    let out = output(&a, 0, "reviewed");
    let n = notes(&out);
    assert_eq!(n.len(), 1, "wrong notes: {}", a.stdout);
    let both = report(&n[0]);
    eprintln!("live: {both}");
    for place in ["top", "end"] {
        let r = &both[place];
        // The panel is capped, so the content is higher than the panel.
        let panel_css = number(r, "overlayHeight") / number(r, "zoom");
        assert!(
            number(r, "scrollHeight") > panel_css + 20.0,
            "the document is not higher than the panel at {place}: {r}"
        );
        assert_send_visible(r);
    }
    assert!(
        number(&both["end"], "scrollY") > number(&both["top"], "scrollY"),
        "the page did not scroll: {both}"
    );
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

#[test]
#[ignore = "needs a running agterm"]
fn review_sends_the_started_note_at_the_deadline() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run(
        "review",
        &session,
        SHORT,
        Some("deadline"),
        &["--timeout", "6"],
    );
    let out = output(&a, 4, "timeout");
    let n = notes(&out);
    assert_eq!(n.len(), 1, "wrong notes: {}", a.stdout);
    assert_note(&n[0], "h2:Rollout/li1", "Prepare");
    assert_eq!(n[0]["note"], "written before the deadline");
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

fn overlay_open(live: &Live, session: &str) -> bool {
    live.session(session)
        .is_some_and(|s| s["overlay"] == Value::Bool(true))
}

/// How long the overlay of the session stays open, from its first sight to its end.
fn open_span(live: &Live, session: &str) -> Duration {
    let limit = Instant::now() + Duration::from_secs(20);
    while !overlay_open(live, session) {
        assert!(Instant::now() < limit, "the overlay did not open");
        sleep(Duration::from_millis(100));
    }
    let start = Instant::now();
    while overlay_open(live, session) {
        assert!(
            start.elapsed() < Duration::from_secs(40),
            "the overlay did not close"
        );
        sleep(Duration::from_millis(100));
    }
    start.elapsed()
}

#[test]
#[ignore = "needs a running agterm"]
fn review_escape_closes_the_card_then_asks_then_dismisses() {
    let mut live = Live::new();
    let session = live.new_session();
    let run = live.spawn(
        "review",
        &session,
        SHORT,
        Some("escape"),
        &["--timeout", "30"],
    );
    // The scenario waits between the two Escape keys. The page must stay open that long.
    let span = open_span(&live, &session);
    let a = live.wait(run, Duration::from_secs(20));
    let out = output(&a, 2, "dismissed");
    assert_eq!(a.stdout, r#"{"status":"dismissed"}"#);
    assert!(out["notes"].is_null(), "dismissed has no notes: {out}");
    assert!(
        span >= ESCAPE_PAUSE_MIN,
        "the page closed after {span:?}, before the second Escape"
    );
    assert_no_session_left(&mut live);
}

/// The page ends after `--idle` seconds, with a queued note and without notes. The deadline rule
/// would send only after 50 s and the run limit is 40 s, so an end in time proves the idle rule.
/// The test session is in the background, so this also covers the hidden page.
#[test]
#[ignore = "needs a running agterm"]
fn review_ends_after_the_idle_time_with_and_without_notes() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run(
        "review",
        &session,
        SHORT,
        Some("idle"),
        &["--idle", "4", "--timeout", "60"],
    );
    let out = output(&a, 4, "timeout");
    let n = notes(&out);
    assert_eq!(n.len(), 1, "wrong notes: {}", a.stdout);
    assert_note(&n[0], "h2:Rollout/li1", "Prepare");
    assert_eq!(n[0]["note"], "left in the queue");
    assert_closed(&live, &session);

    // The same session, a page without a scenario and without a note.
    let start = Instant::now();
    let a = live.run(
        "review",
        &session,
        SHORT,
        None,
        &["--idle", "2", "--timeout", "60"],
    );
    let took = start.elapsed();
    assert_eq!(
        a.code,
        Some(4),
        "stdout: {}\nstderr: {}",
        a.stdout,
        a.stderr
    );
    assert_eq!(a.stdout, r#"{"status":"timeout"}"#);
    assert!(
        took >= Duration::from_secs(2),
        "the page ended after {took:?}, before the idle time"
    );
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

/// Typing keeps the page open past the idle time, and the idle time starts again at the last
/// typing. The scenario writes 8 times with 1 s between the writes, longer than `--idle` 4 in
/// all, and then stops with an open card. The deadline rule would send only after 50 s, so an
/// end within 30 s proves the idle rule. The open card is a started text: the program closes the
/// page and asks in a real dialog to open it again. The test cancels the dialog, as a person
/// who does not answer, and the run ends with the timeout. The test session is in the
/// background, so this also covers the hidden page.
#[test]
#[ignore = "needs a running agterm"]
fn review_stays_open_while_typing_and_ends_after_the_idle_time() {
    let mut live = Live::new();
    let session = live.new_session();
    let run = live.spawn(
        "review",
        &session,
        SHORT,
        Some("typing"),
        &["--idle", "4", "--timeout", "60"],
    );
    let dialog = live.wait_dialog(&session, Duration::from_secs(30));
    // The wall clock, to compare with the `Date.now()` of the last write in the page.
    let end_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is before 1970")
        .as_secs_f64()
        * 1000.0;
    assert!(
        !live.has_overlay(&session),
        "the page is still open under the dialog"
    );
    live.cancel_dialog(&dialog);
    let a = live.wait(run, Duration::from_secs(10));
    let out = output(&a, 4, "timeout");
    let n = notes(&out);
    assert_eq!(n.len(), 1, "wrong notes: {}", a.stdout);
    assert_note(&n[0], "h2:Rollout/li1", "Prepare");
    let r = report(&n[0]);
    eprintln!("live: {r}");
    let max_gap = number(&r, "maxGapMs");
    assert!(
        max_gap < 4000.0,
        "the scenario paused {max_gap} ms between two writes, as long as the idle time: the web \
         view slowed the timers of the hidden page, so the test proves nothing: {r}"
    );
    assert_eq!(
        number(&r, "writes"),
        8.0,
        "the page closed while the scenario typed: {r}"
    );
    let typed = number(&r, "lastMs") - number(&r, "firstMs");
    assert!(
        typed > 4000.0,
        "the typing lasted only {typed} ms, not longer than the idle time: {r}"
    );
    let after = end_ms - number(&r, "lastMs");
    assert!(
        (4000.0..=12000.0).contains(&after),
        "the page ended {after} ms after the last write, not 4-12 s: {r}"
    );
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

#[test]
#[ignore = "needs a running agterm"]
fn review_shows_earlier_notes_and_sends_only_new_ones() {
    let mut live = Live::new();
    let session = live.new_session();
    let notes_file = fixture_path("live-notes.json");
    let a = live.run(
        "review",
        &session,
        SHORT,
        Some("earlier"),
        &["--timeout", "30", "--notes", &notes_file],
    );
    let out = output(&a, 0, "reviewed");
    let n = notes(&out);
    assert_eq!(
        n.len(),
        1,
        "the output holds more than this run: {}",
        a.stdout
    );
    assert_eq!(n[0]["at"], "h2:Rollout/li2");
    let r = report(&n[0]);
    let text_of = |key: &str| r[key].as_str().unwrap_or_default().to_string();
    // Two earlier notes sit at a block. The third has no block: it is in the list `#orphans`.
    assert_eq!(r["asides"], 2, "wrong number of earlier notes: {r}");
    assert_eq!(
        r["afterParagraph"], true,
        "the earlier note is not directly after its paragraph: {r}"
    );
    let text = text_of("asideText");
    assert!(
        text.contains("switch DNS") && text.contains("who owns this?"),
        "wrong earlier note: {r}"
    );
    assert!(
        r["paragraphBadge"].is_null(),
        "the unchanged note has a badge: {r}"
    );
    assert_eq!(r["li1Badge"], "text changed", "wrong badge in li1: {r}");
    let li1 = text_of("li1Text");
    assert!(
        li1.contains("an older step that was removed") && li1.contains("is this still true?"),
        "wrong earlier note in li1: {r}"
    );
    assert_eq!(r["orphans"], true, "no list of lost notes: {r}");
    assert_eq!(
        r["orphansBeforeDoc"], true,
        "the list of lost notes is not above the document: {r}"
    );
    let lost = text_of("orphansText");
    assert!(
        ["h2:Gone/p9", "a block of an older file", "where did it go?"]
            .iter()
            .all(|s| lost.contains(s)),
        "wrong list of lost notes: {r}"
    );
    assert_eq!(
        r["notedBefore"], 0,
        "an earlier note set the class noted: {r}"
    );
    assert_eq!(
        r["cardAfterEarlierClick"], false,
        "a click on an earlier note opened the card: {r}"
    );
    assert_no_session_left(&mut live);
}

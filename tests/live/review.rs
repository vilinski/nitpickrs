//! Live tests of the `review` page. The scenario script `review_scenario.js` clicks blocks,
//! selects text, writes notes and presses buttons inside the page. It reports its measures as
//! the text of a note. A step that goes wrong becomes a note `scenario error: ...`.

use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::harness::{Ask, Live, fixture_path};
use super::{assert_no_session_left, number};

const SHORT: &str = "live-review.md";
const LONG: &str = "review.md";
/// The scenario waits 4 s between the two Escape keys. The page must stay open for most of it.
const ESCAPE_PAUSE_MIN: Duration = Duration::from_millis(3500);

/// The JSON that `nitpickrs review` printed. A scenario error fails the test with its reason.
fn output(a: &Ask, code: i32, status: &str) -> Value {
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

fn notes(out: &Value) -> &[Value] {
    out["notes"].as_array().map_or(&[][..], Vec::as_slice)
}

/// The report that the scenario wrote as the text of a note.
fn report(note: &Value) -> Value {
    let text = note["note"].as_str().unwrap_or_default();
    serde_json::from_str(text).unwrap_or_else(|_| panic!("the note is no report: {note}"))
}

fn assert_note(n: &Value, at: &str, quote: &str) {
    assert_eq!(n["at"], at, "wrong block: {n}");
    assert_eq!(n["quote"], quote, "wrong quote: {n}");
}

fn assert_closed(live: &Live, session: &str) {
    assert!(
        !live.has_overlay(session),
        "the overlay is still open after the answer"
    );
}

/// The panel height is the body height x the page zoom, and `#send` is inside the panel.
fn assert_fits(r: &Value) {
    let zoom = number(r, "zoom");
    let panel = number(r, "overlayHeight");
    let want = number(r, "bodyHeight") * zoom;
    assert!(
        (panel - want).abs() <= 2.0,
        "the panel height {panel} pt is not body height x zoom {want} pt: {r}"
    );
    assert_send_visible(r);
}

/// `#send` is completely inside the visible area: the panel, and the window when it follows.
fn assert_send_visible(r: &Value) {
    let panel_css = number(r, "overlayHeight") / number(r, "zoom");
    let (top, bottom) = (number(r, "sendTop"), number(r, "sendBottom"));
    assert!(
        top >= 0.0 && bottom <= panel_css,
        "Send is not inside the panel ({panel_css} CSS px): {r}"
    );
    // A background session may not resize its web view with the panel.
    if (number(r, "innerHeight") - panel_css).abs() <= 2.0 {
        assert!(
            bottom <= number(r, "innerHeight"),
            "Send is below the window: {r}"
        );
    }
}

#[test]
#[ignore = "needs a running agterm"]
fn review_fits_and_collects_a_click_and_a_selection() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.review(&session, SHORT, Some("notes"), &["--timeout", "30"]);
    let out = output(&a, 0, "reviewed");
    let n = notes(&out);
    assert_eq!(n.len(), 2, "wrong notes: {}", a.stdout);
    assert_note(&n[0], "h2:Rollout/li1", "Prepare");
    let first = report(&n[0]);
    eprintln!("live: {first}");
    assert_fits(&first);
    assert!(
        (number(&first, "overlayWidth") - 768.0).abs() < 0.5,
        "the panel width is not 768 pt: {first}"
    );
    assert_note(&n[1], "h2:Rollout/p1", "switch DNS");
    assert_eq!(n[1]["note"], "second note");
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

#[test]
#[ignore = "needs a running agterm"]
fn review_keeps_the_bottom_bar_visible_in_a_long_document() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.review(&session, LONG, Some("long"), &["--timeout", "40"]);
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
    let a = live.review(&session, SHORT, Some("deadline"), &["--timeout", "6"]);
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
    let run = live.spawn_review(&session, SHORT, Some("escape"), &["--timeout", "30"]);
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

#[test]
#[ignore = "needs a running agterm"]
fn review_shows_earlier_notes_and_sends_only_new_ones() {
    let mut live = Live::new();
    let session = live.new_session();
    let notes_file = fixture_path("live-notes.json");
    let a = live.review(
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
    assert_eq!(r["asides"], 1, "wrong number of earlier notes: {r}");
    assert_eq!(
        r["afterParagraph"], true,
        "the earlier note is not directly after its paragraph: {r}"
    );
    let text = r["asideText"].as_str().unwrap_or_default();
    assert!(
        text.contains("switch DNS") && text.contains("who owns this?"),
        "wrong earlier note: {r}"
    );
    assert_no_session_left(&mut live);
}

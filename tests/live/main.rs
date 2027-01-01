//! Live tests of the `ask` page in a real agterm. Run them with
//! `cargo test --test live -- --ignored`. Each test makes its own background session, runs the
//! real `nitpickrs` binary against it, and always closes the session.
//!
//! A scenario script (`scenario.js`) acts inside the page: it measures the panel, clicks and
//! presses Escape. It does not prove the behaviour of a real mouse or a real keyboard.
//! The test never changes the page zoom: agterm has one zoom for all pages, and
//! `tests/fit_harness.js` covers other values.
//!
//! This file holds the `ask` tests and the status test of both commands. `review.rs` holds the
//! tests of the live review, and `review_diagram.rs` those of messages on a Mermaid diagram.
//! `proxy.rs` adds the scenario to the page of the live review. `theme.rs` holds the tests of the theme menu of both pages. `visuals.rs` holds
//! the test of `ask` with a context, diagrams, pictures and 2 questions. `harness.rs` is the guard.
//! `Live::spawn` gives `nitpickrs` the pane id of the test session, never the inherited one.

//! The clamshell module checks the lid before each live test.
mod clamshell;
mod control;
mod harness;
mod proxy;
mod review;
mod review_diagram;
mod theme;
mod timer;
mod visuals;

use std::thread::sleep;
use std::time::{Duration, Instant};

use harness::{Ask, Live};
use serde_json::Value;

const FIXTURE: &str = "ask.md";
const PANEL_WIDTH: f64 = 768.0;

fn number(v: &Value, key: &str) -> f64 {
    v[key]
        .as_f64()
        .unwrap_or_else(|| panic!("the report has no number `{key}`: {v}"))
}

/// The report that the scenario script wrote as the note of the answer, and the answer itself.
fn parse_report(a: &Ask) -> (Value, Value) {
    let out: Value = serde_json::from_str(&a.stdout)
        .unwrap_or_else(|e| panic!("stdout is no JSON ({e}): {}\n{}", a.stdout, a.stderr));
    let note = out["a"]["note"]
        .as_str()
        .unwrap_or_else(|| panic!("the answer has no note: {out}\n{}", a.stderr));
    let report: Value = serde_json::from_str(note)
        .unwrap_or_else(|_| panic!("the scenario sent no report: {note}"));
    (report, out["a"].clone())
}

/// The panel height is the body height x the page zoom, and `#send` is inside the panel.
/// agterm caps a panel at 80% of the session, and the page then does not fit.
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

fn assert_panel_width(r: &Value) {
    assert!(
        (number(r, "overlayWidth") - PANEL_WIDTH).abs() < 0.5,
        "the panel width is not {PANEL_WIDTH} pt: {r}"
    );
}

/// Opens `ask` in `session` with the scenario `mode`, and checks the fit and the answer.
fn fit_and_answer(live: &mut Live, session: &str, mode: &str, q1: &str) {
    let a = live.run("ask", session, FIXTURE, Some(mode), &["--timeout", "20"]);
    assert_eq!(
        a.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        a.stdout,
        a.stderr
    );
    let (report, answer) = parse_report(&a);
    assert_eq!(
        answer["q1"],
        serde_json::json!([q1]),
        "wrong answer: {answer}\n{report}"
    );
    let status =
        serde_json::from_str::<Value>(&a.stdout).expect("stdout is JSON")["status"].clone();
    assert_eq!(status, "answered", "{}", a.stdout);
    eprintln!("live: {report}");
    assert_fits(&report);
    assert_panel_width(&report);
    assert!(
        !live.has_overlay(session),
        "the overlay is still open after the answer"
    );
}

fn assert_no_session_left(live: &mut Live) {
    let left = live.finish();
    assert!(left.is_empty(), "sessions left open: {left:?}");
}

#[test]
#[ignore = "needs a running agterm"]
fn ask_panel_fits_and_send_answers() {
    let mut live = Live::new();
    let session = live.new_session();
    fit_and_answer(&mut live, &session, "answer", "redis");
    assert_no_session_left(&mut live);
}

#[test]
#[ignore = "needs a running agterm"]
fn ask_panel_fits_with_a_second_page_of_the_same_title() {
    let mut live = Live::new();
    let other = live.new_session();
    // The second page has no scenario. It stays open while the first page is tested.
    let second = live.spawn("ask", &other, FIXTURE, None, &["--timeout", "60"]);
    live.wait_loaded(&other);
    let session = live.new_session();
    fit_and_answer(&mut live, &session, "second-card", "postgres-table");
    // End the second page as its close button does.
    live.close_overlay(&other);
    let a = live.wait(second, Duration::from_secs(20));
    assert_eq!(
        a.code,
        Some(2),
        "stdout: {}\nstderr: {}",
        a.stdout,
        a.stderr
    );
    assert_eq!(a.stdout, r#"{"status":"dismissed"}"#);
    assert_no_session_left(&mut live);
}

#[test]
#[ignore = "needs a running agterm"]
fn ask_times_out_and_closes_the_page() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run("ask", &session, FIXTURE, None, &["--timeout", "3"]);
    assert_eq!(
        a.code,
        Some(4),
        "stdout: {}\nstderr: {}",
        a.stdout,
        a.stderr
    );
    assert_eq!(a.stdout, r#"{"status":"timeout"}"#);
    assert!(
        !live.has_overlay(&session),
        "the overlay is still open after the timeout"
    );
    assert_no_session_left(&mut live);
}

/// The status in the tree entry of a session. A session without a status is `idle`.
fn status_of(live: &Live, session: &str) -> String {
    live.session(session)
        .and_then(|s| s["status"].as_str().map(str::to_string))
        .unwrap_or_else(|| "idle".to_string())
}

/// Polls up to 5 s until the session has this status, and returns the last status seen.
fn wait_status(live: &Live, session: &str, want: &str) -> String {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let now = status_of(live, session);
        if now == want || Instant::now() >= end {
            return now;
        }
        sleep(Duration::from_millis(200));
    }
}

/// Opens a page without a scenario, checks that the session is `blocked` while the page is open,
/// closes the page as its close button does, and returns the status after it.
fn blocked_while_open(live: &mut Live, session: &str, command: &str, fixture: &str) -> String {
    let args: &[&str] = if command == "ask" {
        &["--timeout", "60"]
    } else {
        &[]
    };
    let run = live.spawn(command, session, fixture, None, args);
    live.wait_loaded(session);
    let blocked = wait_status(live, session, "blocked");
    assert_eq!(
        blocked, "blocked",
        "{command}: no `blocked` while the page is open"
    );
    live.close_overlay(session);
    let a = live.wait(run, Duration::from_secs(20));
    assert_eq!(
        a.code,
        Some(2),
        "stdout: {}\nstderr: {}",
        a.stdout,
        a.stderr
    );
    assert_eq!(a.stdout, r#"{"status":"dismissed"}"#);
    status_of(live, session)
}

/// `ask` and `review` set the status `blocked` while the page is open and set the earlier status
/// back after it. The test session has its own pane id, so the owner is not touched.
///
/// Known weak point (specified behaviour): `read_tree` reads only the frontmost window. When the
/// owner changes the front window during the test, the presenter does not find the session and
/// restores `active`, so the last check can fail then.
#[test]
#[ignore = "needs a running agterm"]
fn status_is_blocked_while_a_page_is_open_and_restored_after_it() {
    let mut live = Live::new();
    let session = live.new_session();
    assert_eq!(status_of(&live, &session), "idle", "a new session is idle");

    // (a) An idle session is idle again after `ask`.
    let after = blocked_while_open(&mut live, &session, "ask", FIXTURE);
    assert_eq!(after, "idle", "ask did not restore the idle status");

    // (b) `completed` and not `active`: `active` is also the fallback for an unknown session.
    live.set_status(&session, "completed");
    assert_eq!(status_of(&live, &session), "completed");
    let after = blocked_while_open(&mut live, &session, "review", "live-review.md");
    assert_eq!(
        after, "completed",
        "review did not restore the completed status"
    );
    assert_no_session_left(&mut live);
}

#[test]
#[ignore = "needs a running agterm"]
fn ask_escape_dismisses_the_page() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run(
        "ask",
        &session,
        FIXTURE,
        Some("escape"),
        &["--timeout", "20"],
    );
    assert_eq!(
        a.code,
        Some(2),
        "stdout: {}\nstderr: {}",
        a.stdout,
        a.stderr
    );
    assert_eq!(a.stdout, r#"{"status":"dismissed"}"#);
    assert!(
        !live.has_overlay(&session),
        "the overlay is still open after Escape"
    );
    assert_no_session_left(&mut live);
}

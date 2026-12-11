//! Live tests of the `ask` page in a real agterm. Run them with
//! `cargo test --test live -- --ignored`. Each test makes its own background session, runs the
//! real `nitpickrs` binary against it, and always closes the session.
//!
//! A scenario script (`scenario.js`) acts inside the page: it measures the panel, clicks and
//! presses Escape. It does not prove the behaviour of a real mouse or a real keyboard.
//! The test never changes the page zoom: agterm has one zoom for all pages, and
//! `tests/fit_harness.js` covers other values.

mod harness;
mod review;

use std::time::Duration;

use harness::{Ask, Live};
use serde_json::Value;

const FIXTURE: &str = "ask.md";
const PANEL_WIDTH: f64 = 768.0;

/// The numbers that the scenario script reports in the note of the answer.
struct Report {
    zoom: f64,
    body_height: f64,
    overlay_width: f64,
    overlay_height: f64,
    inner_height: f64,
    send_top: f64,
    send_bottom: f64,
}

fn number(v: &Value, key: &str) -> f64 {
    v[key]
        .as_f64()
        .unwrap_or_else(|| panic!("the report has no number `{key}`: {v}"))
}

impl Report {
    fn parse(a: &Ask) -> (Self, Value) {
        let out: Value = serde_json::from_str(&a.stdout)
            .unwrap_or_else(|e| panic!("stdout is no JSON ({e}): {}\n{}", a.stdout, a.stderr));
        let note = out["a"]["note"]
            .as_str()
            .unwrap_or_else(|| panic!("the answer has no note: {out}\n{}", a.stderr));
        let v: Value = serde_json::from_str(note)
            .unwrap_or_else(|_| panic!("the scenario sent no report: {note}"));
        let report = Self {
            zoom: number(&v, "zoom"),
            body_height: number(&v, "bodyHeight"),
            overlay_width: number(&v, "overlayWidth"),
            overlay_height: number(&v, "overlayHeight"),
            inner_height: number(&v, "innerHeight"),
            send_top: number(&v, "sendTop"),
            send_bottom: number(&v, "sendBottom"),
        };
        (report, out["a"].clone())
    }

    /// All numbers, for the failure text.
    fn numbers(&self) -> String {
        format!(
            "zoom {}, body height {} CSS px (x zoom = {} pt), panel {} x {} pt, \
             innerHeight {} CSS px, #send top {} bottom {} CSS px; \
             agterm caps a panel at 80% of the session",
            self.zoom,
            self.body_height,
            self.body_height * self.zoom,
            self.overlay_width,
            self.overlay_height,
            self.inner_height,
            self.send_top,
            self.send_bottom
        )
    }

    fn check(&self) {
        let n = self.numbers();
        eprintln!("live: {n}");
        let want = self.body_height * self.zoom;
        assert!(
            (self.overlay_height - want).abs() <= 2.0,
            "the panel height does not fit the content: {n}"
        );
        assert!(
            (self.overlay_width - PANEL_WIDTH).abs() < 0.5,
            "the panel width is not 768 pt: {n}"
        );
        assert!(
            self.send_top >= 0.0 && self.send_bottom <= self.overlay_height / self.zoom,
            "Send is not inside the panel: {n}"
        );
        // A background session may not resize its web view with the panel. Check the
        // window height only when it follows the panel.
        if (self.inner_height - self.overlay_height / self.zoom).abs() <= 2.0 {
            assert!(
                self.send_bottom <= self.inner_height,
                "Send is below the window height: {n}"
            );
        }
    }
}

/// Opens `ask` in `session` with the scenario `mode`, and checks the fit and the answer.
fn fit_and_answer(live: &mut Live, session: &str, mode: &str, q1: &str) {
    let a = live.ask(session, FIXTURE, Some(mode), &["--timeout", "20"]);
    assert_eq!(
        a.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        a.stdout,
        a.stderr
    );
    let (report, answer) = Report::parse(&a);
    assert_eq!(
        answer["q1"],
        serde_json::json!([q1]),
        "wrong answer: {answer}\n{}",
        report.numbers()
    );
    let status =
        serde_json::from_str::<Value>(&a.stdout).expect("stdout is JSON")["status"].clone();
    assert_eq!(status, "answered", "{}", a.stdout);
    report.check();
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
    let second = live.spawn_ask(&other, FIXTURE, None, &["--timeout", "60"]);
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
    let a = live.ask(&session, FIXTURE, None, &["--timeout", "3"]);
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

#[test]
#[ignore = "needs a running agterm"]
fn ask_escape_dismisses_the_page() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.ask(&session, FIXTURE, Some("escape"), &["--timeout", "20"]);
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

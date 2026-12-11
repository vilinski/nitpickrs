//! Unit tests of the ask and review flow.

use super::*;
use crate::answer::Note;
use std::collections::VecDeque;

struct Fake {
    states: VecDeque<Result<PageState, PresentError>>,
    calls: Vec<String>,
}

impl Fake {
    fn new(states: Vec<PageState>) -> Self {
        Self::with(states.into_iter().map(Ok).collect())
    }

    fn with(states: Vec<Result<PageState, PresentError>>) -> Self {
        Self {
            states: states.into(),
            calls: Vec::new(),
        }
    }
}

impl Presenter for Fake {
    fn open(&mut self, _html: &str) -> Result<String, PresentError> {
        self.calls.push("open".into());
        Ok("p1".into())
    }
    fn poll(&mut self, page: &str) -> Result<PageState, PresentError> {
        self.calls.push(format!("poll {page}"));
        self.states.pop_front().unwrap_or(Ok(PageState::Open))
    }
    fn close_overlay(&mut self, page: &str) {
        self.calls.push(format!("close_overlay {page}"));
    }
    fn close(&mut self, page: &str) {
        self.calls.push(format!("close {page}"));
    }
    fn signal_waiting(&mut self) {
        self.calls.push("signal_waiting".into());
    }
    fn clear_waiting(&mut self) {
        self.calls.push("clear_waiting".into());
    }
}

const LONG: Duration = Duration::from_secs(60);
const NONE: Duration = Duration::ZERO;

/// The number of temp file removals (`close`, not `close_overlay`).
fn closes(f: &Fake) -> usize {
    f.calls.iter().filter(|c| c.starts_with("close ")).count()
}

fn overlay_closes(f: &Fake) -> usize {
    f.calls
        .iter()
        .filter(|c| c.starts_with("close_overlay "))
        .count()
}

/// The calls of a page that is open at the timeout, with timeout zero.
const TIMEOUT_CALLS: [&str; 4] = ["poll p1", "close_overlay p1", "poll p1", "close p1"];

#[test]
fn answered_after_two_open_states() {
    let mut f = Fake::new(vec![
        PageState::Open,
        PageState::Open,
        PageState::Submitted(r#"{"q1":["redis"],"note":"n"}"#.into()),
    ]);
    let o = ask(&mut f, "<html>", LONG, NONE).unwrap();
    let Outcome::Answered { a } = o else {
        panic!("{o:?}")
    };
    assert_eq!(a.q1, vec!["redis"]);
    assert_eq!(a.note.as_deref(), Some("n"));
    assert_eq!(
        f.calls,
        [
            "open",
            "signal_waiting",
            "poll p1",
            "poll p1",
            "poll p1",
            "close_overlay p1",
            "close p1",
            "clear_waiting"
        ]
    );
}

#[test]
fn dismissed_removes_files_but_sends_no_overlay_close() {
    let mut f = Fake::new(vec![PageState::Dismissed]);
    assert_eq!(
        wait_page(&mut f, "p1", LONG, NONE, parse_answered).unwrap(),
        Outcome::Dismissed
    );
    assert_eq!(closes(&f), 1);
    assert_eq!(overlay_closes(&f), 0);
}

#[test]
fn ask_dismissed_gives_the_status_back() {
    let mut f = Fake::new(vec![PageState::Dismissed]);
    assert_eq!(
        ask(&mut f, "<html>", LONG, NONE).unwrap(),
        Outcome::Dismissed
    );
    assert_eq!(
        f.calls,
        [
            "open",
            "signal_waiting",
            "poll p1",
            "close p1",
            "clear_waiting"
        ]
    );
}

#[test]
fn ask_timeout_gives_the_status_back() {
    let mut f = Fake::new(vec![]);
    assert_eq!(
        ask(&mut f, "<html>", NONE, NONE).unwrap(),
        Outcome::Timeout { notes: vec![] }
    );
    assert_eq!(
        f.calls,
        [
            "open",
            "signal_waiting",
            "poll p1",
            "close_overlay p1",
            "poll p1",
            "close p1",
            "clear_waiting"
        ]
    );
}

#[test]
fn poll_error_gives_the_status_back_and_is_returned() {
    for run_review in [false, true] {
        let mut f = Fake::with(vec![Err(PresentError::Failed("gone".into()))]);
        let e = if run_review {
            review(&mut f, "<html>", LONG, NONE)
        } else {
            ask(&mut f, "<html>", LONG, NONE)
        }
        .unwrap_err();
        assert!(matches!(&e, FlowError::Present(PresentError::Failed(m)) if m == "gone"));
        assert_eq!(e.exit_code(), 1);
        assert_eq!(
            f.calls,
            ["open", "signal_waiting", "poll p1", "clear_waiting"]
        );
    }
}

#[test]
fn invalid_value_gives_the_status_back_and_is_returned() {
    let value = PageState::Submitted("not json".into());
    let mut f = Fake::new(vec![value.clone()]);
    let e = ask(&mut f, "<html>", LONG, NONE).unwrap_err();
    assert!(matches!(e, FlowError::Answer(_)));
    assert_eq!(e.exit_code(), 1);
    assert_eq!(
        f.calls,
        [
            "open",
            "signal_waiting",
            "poll p1",
            "close_overlay p1",
            "close p1",
            "clear_waiting"
        ]
    );
    let mut f = Fake::new(vec![value]);
    assert!(matches!(
        review(&mut f, "<html>", LONG, NONE),
        Err(FlowError::Answer(_))
    ));
    assert_eq!(f.calls.last().map(String::as_str), Some("clear_waiting"));
}

#[test]
fn timeout_polls_once_closes_overlay_polls_again_and_removes_files() {
    let mut f = Fake::new(vec![]);
    assert_eq!(
        wait_page(&mut f, "p1", NONE, NONE, parse_answered).unwrap(),
        Outcome::Timeout { notes: vec![] }
    );
    assert_eq!(f.calls, TIMEOUT_CALLS);
}

#[test]
fn valid_answer_at_the_last_poll_is_answered() {
    let mut f = Fake::new(vec![
        PageState::Open,
        PageState::Submitted(r#"{"q1":["pg"]}"#.into()),
    ]);
    let o = wait_page(&mut f, "p1", NONE, NONE, parse_answered).unwrap();
    let Outcome::Answered { a } = o else {
        panic!("{o:?}")
    };
    assert_eq!(a.q1, vec!["pg"]);
    assert_eq!(f.calls, TIMEOUT_CALLS);
}

#[test]
fn dismissed_at_the_last_poll_is_timeout() {
    // The terminal reports the page that we closed as dismissed.
    let mut f = Fake::new(vec![PageState::Open, PageState::Dismissed]);
    assert_eq!(
        wait_page(&mut f, "p1", NONE, NONE, parse_answered).unwrap(),
        Outcome::Timeout { notes: vec![] }
    );
    assert_eq!(f.calls, TIMEOUT_CALLS);
}

#[test]
fn poll_error_at_the_last_poll_is_timeout() {
    let mut f = Fake::with(vec![
        Ok(PageState::Open),
        Err(PresentError::Failed("gone".into())),
    ]);
    assert_eq!(
        wait_page(&mut f, "p1", NONE, NONE, parse_answered).unwrap(),
        Outcome::Timeout { notes: vec![] }
    );
    assert_eq!(f.calls, TIMEOUT_CALLS);
}

#[test]
fn invalid_value_at_the_last_poll_is_timeout() {
    let mut f = Fake::new(vec![
        PageState::Open,
        PageState::Submitted("not json".into()),
    ]);
    assert_eq!(
        wait_page(&mut f, "p1", NONE, NONE, parse_answered).unwrap(),
        Outcome::Timeout { notes: vec![] }
    );
    assert_eq!(f.calls, TIMEOUT_CALLS);
}

#[test]
fn answer_at_timeout_zero_is_still_seen() {
    let mut f = Fake::new(vec![PageState::Submitted(r#"{"q1":[]}"#.into())]);
    let o = wait_page(&mut f, "p1", NONE, NONE, parse_answered).unwrap();
    assert!(matches!(o, Outcome::Answered { .. }));
    assert_eq!(closes(&f), 1);
}

#[test]
fn invalid_submitted_value_is_failed_and_closes() {
    let mut f = Fake::new(vec![PageState::Submitted("not json".into())]);
    let e = wait_page(&mut f, "p1", LONG, NONE, parse_answered).unwrap_err();
    assert!(matches!(e, FlowError::Answer(_)));
    assert_eq!(e.exit_code(), 1);
    assert_eq!(overlay_closes(&f), 1);
    assert_eq!(closes(&f), 1);
}

fn note(at: &str, text: &str) -> Note {
    Note {
        at: at.into(),
        quote: None,
        note: text.into(),
    }
}

#[test]
fn review_done_true_is_reviewed() {
    let mut f = Fake::new(vec![
        PageState::Open,
        PageState::Submitted(r#"{"done":true,"notes":[{"at":"L1","note":"n"}]}"#.into()),
    ]);
    let o = review(&mut f, "<html>", LONG, NONE).unwrap();
    assert_eq!(
        o,
        Outcome::Reviewed {
            notes: vec![note("L1", "n")]
        }
    );
    assert_eq!(o.exit_code(), 0);
    assert_eq!(
        f.calls,
        [
            "open",
            "signal_waiting",
            "poll p1",
            "poll p1",
            "close_overlay p1",
            "close p1",
            "clear_waiting"
        ]
    );
}

#[test]
fn review_done_false_before_the_deadline_is_timeout_with_notes() {
    let mut f = Fake::new(vec![PageState::Submitted(
        r#"{"done":false,"notes":[{"at":"L2","note":"m"}]}"#.into(),
    )]);
    let o = review(&mut f, "<html>", LONG, NONE).unwrap();
    assert_eq!(
        o,
        Outcome::Timeout {
            notes: vec![note("L2", "m")]
        }
    );
    assert_eq!(o.exit_code(), 4);
    assert_eq!(
        f.calls,
        [
            "open",
            "signal_waiting",
            "poll p1",
            "close_overlay p1",
            "close p1",
            "clear_waiting"
        ]
    );
}

#[test]
fn review_done_true_at_the_last_poll_is_reviewed() {
    let mut f = Fake::new(vec![
        PageState::Open,
        PageState::Submitted(r#"{"done":true,"notes":[]}"#.into()),
    ]);
    let o = wait_page(&mut f, "p1", NONE, NONE, parse_review).unwrap();
    assert_eq!(o, Outcome::Reviewed { notes: vec![] });
    assert_eq!(f.calls, TIMEOUT_CALLS);
}

#[test]
fn review_without_value_at_the_deadline_is_timeout_without_notes() {
    let mut f = Fake::new(vec![]);
    let o = wait_page(&mut f, "p1", NONE, NONE, parse_review).unwrap();
    assert_eq!(o, Outcome::Timeout { notes: vec![] });
    assert_eq!(o.to_json().unwrap(), r#"{"status":"timeout"}"#);
    assert_eq!(f.calls, TIMEOUT_CALLS);
}

#[test]
fn invalid_review_value_is_failed_and_closes() {
    let mut f = Fake::new(vec![PageState::Submitted(r#"{"q1":[]}"#.into())]);
    let e = review(&mut f, "<html>", LONG, NONE).unwrap_err();
    assert!(matches!(e, FlowError::Answer(_)));
    assert_eq!(overlay_closes(&f), 1);
    assert_eq!(closes(&f), 1);
    assert_eq!(f.calls.last().map(String::as_str), Some("clear_waiting"));
}

#[test]
fn close_after_is_5_seconds_before_the_timeout_or_a_quarter_less() {
    let secs = Duration::from_secs;
    assert_eq!(close_after(secs(600)), secs(595));
    assert_eq!(close_after(secs(20)), secs(15));
    assert_eq!(close_after(secs(8)), secs(6));
    assert_eq!(close_after(NONE), NONE);
    assert_eq!(close_after(secs(u64::MAX)), secs(u64::MAX - 5));
}

#[test]
fn open_error_is_returned_and_touches_no_status() {
    /// A presenter that cannot open and records every call.
    struct Bad {
        calls: Vec<&'static str>,
    }
    impl Presenter for Bad {
        fn open(&mut self, _: &str) -> Result<String, PresentError> {
            self.calls.push("open");
            Err(PresentError::Unavailable("taken".into()))
        }
        fn poll(&mut self, _: &str) -> Result<PageState, PresentError> {
            unreachable!()
        }
        fn close_overlay(&mut self, _: &str) {}
        fn close(&mut self, _: &str) {}
        fn signal_waiting(&mut self) {
            self.calls.push("signal_waiting");
        }
        fn clear_waiting(&mut self) {
            self.calls.push("clear_waiting");
        }
    }
    for run_review in [false, true] {
        let mut p = Bad { calls: Vec::new() };
        let e = if run_review {
            review(&mut p, "x", NONE, NONE)
        } else {
            ask(&mut p, "x", NONE, NONE)
        }
        .unwrap_err();
        assert!(matches!(
            &e,
            FlowError::Present(PresentError::Unavailable(m)) if m == "taken"
        ));
        assert_eq!(e.exit_code(), 3);
        assert_eq!(p.calls, ["open"]);
    }
}

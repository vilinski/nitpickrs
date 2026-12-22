//! Unit tests of the ask and review flow.

use super::*;
use crate::answer::Note;
use std::collections::VecDeque;

/// A presenter that plays back page states and dialog answers, and records every call.
struct Fake {
    states: VecDeque<Result<PageState, PresentError>>,
    again: VecDeque<bool>,
    calls: Vec<String>,
    pages: Vec<String>,
}

impl Fake {
    fn new(states: Vec<PageState>) -> Self {
        Self::with(states.into_iter().map(Ok).collect())
    }

    fn with(states: Vec<Result<PageState, PresentError>>) -> Self {
        Self {
            states: states.into(),
            again: VecDeque::new(),
            calls: Vec::new(),
            pages: Vec::new(),
        }
    }

    /// The answers of the dialog, in order. No answer left means No.
    fn again(mut self, answers: &[bool]) -> Self {
        self.again = answers.iter().copied().collect();
        self
    }
}

impl Presenter for Fake {
    fn open(&mut self, html: &str) -> Result<String, PresentError> {
        self.pages.push(html.into());
        let id = format!("p{}", self.pages.len());
        self.calls.push(format!("open {id}"));
        Ok(id)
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
    fn ask_again(&mut self) -> bool {
        self.calls.push("ask_again".into());
        self.again.pop_front().unwrap_or(false)
    }
}

const NONE: Duration = Duration::ZERO;

/// The page: the kept text in brackets, or `first`.
fn render(kept: Option<&str>) -> String {
    kept.map_or_else(|| "first".into(), |k| format!("[{k}]"))
}

fn submitted(value: &str) -> PageState {
    PageState::Submitted(value.into())
}

fn note(at: &str, text: &str) -> Note {
    Note {
        at: at.into(),
        quote: None,
        note: text.into(),
    }
}

const ASK_TIME_UP_WITH_TEXT: &str = r#"{"timeout":true,"q1":["b"],"note":"half"}"#;
const REVIEW_TIME_UP_WITH_DRAFT: &str =
    r#"{"done":false,"notes":[{"at":"L1","note":"a"},{"at":"L2","note":"half"}],"draft":1}"#;

#[test]
fn answered_after_two_open_states() {
    let mut f = Fake::new(vec![
        PageState::Open,
        PageState::Open,
        submitted(r#"{"q1":["redis"],"note":"n"}"#),
    ]);
    let o = ask(&mut f, render, 1, NONE).unwrap();
    let Outcome::Answered { a } = o else {
        panic!("{o:?}")
    };
    assert_eq!(a.selected, [["redis"]]);
    assert_eq!(a.note.as_deref(), Some("n"));
    assert_eq!(f.pages, ["first"]);
    assert_eq!(
        f.calls,
        [
            "open p1",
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
    for run_review in [false, true] {
        let mut f = Fake::new(vec![PageState::Dismissed]);
        let o = if run_review {
            review(&mut f, render, NONE)
        } else {
            ask(&mut f, render, 1, NONE)
        }
        .unwrap();
        assert_eq!(o, Outcome::Dismissed);
        assert_eq!(
            f.calls,
            [
                "open p1",
                "signal_waiting",
                "poll p1",
                "close p1",
                "clear_waiting"
            ]
        );
    }
}

mod timer;

#[test]
fn a_failed_reopen_gives_the_status_back_and_is_returned() {
    /// Opens the first page, then fails.
    struct Once(Fake);
    impl Presenter for Once {
        fn open(&mut self, html: &str) -> Result<String, PresentError> {
            if self.0.pages.is_empty() {
                self.0.open(html)
            } else {
                Err(PresentError::Unavailable("taken".into()))
            }
        }
        fn poll(&mut self, page: &str) -> Result<PageState, PresentError> {
            self.0.poll(page)
        }
        fn close_overlay(&mut self, page: &str) {
            self.0.close_overlay(page);
        }
        fn close(&mut self, page: &str) {
            self.0.close(page);
        }
        fn signal_waiting(&mut self) {
            self.0.signal_waiting();
        }
        fn clear_waiting(&mut self) {
            self.0.clear_waiting();
        }
        fn ask_again(&mut self) -> bool {
            self.0.ask_again()
        }
    }
    let mut r = Once(Fake::new(vec![submitted(REVIEW_TIME_UP_WITH_DRAFT)]).again(&[true]));
    assert_eq!(
        review(&mut r, render, NONE).unwrap(),
        Outcome::Timeout {
            notes: vec![note("L1", "a"), note("L2", "half")]
        }
    );
    let mut p = Once(Fake::new(vec![submitted(ASK_TIME_UP_WITH_TEXT)]).again(&[true]));
    let e = ask(&mut p, render, 1, NONE).unwrap_err();
    assert_eq!(e.exit_code(), 3);
    assert_eq!(p.0.calls.last().map(String::as_str), Some("clear_waiting"));
}

#[test]
fn poll_error_gives_the_status_back_and_is_returned() {
    for run_review in [false, true] {
        let mut f = Fake::with(vec![Err(PresentError::Failed("gone".into()))]);
        let e = if run_review {
            review(&mut f, render, NONE)
        } else {
            ask(&mut f, render, 1, NONE)
        }
        .unwrap_err();
        assert!(matches!(&e, FlowError::Present(PresentError::Failed(m)) if m == "gone"));
        assert_eq!(e.exit_code(), 1);
        assert_eq!(
            f.calls,
            [
                "open p1",
                "signal_waiting",
                "poll p1",
                "close_overlay p1",
                "close p1",
                "clear_waiting"
            ]
        );
    }
}

#[test]
fn invalid_value_closes_gives_the_status_back_and_is_returned() {
    for (run_review, value) in [
        (false, "not json"),
        (false, r#"{"timeout":true}"#),
        (true, "not json"),
        (true, r#"{"q1":[]}"#),
    ] {
        let mut f = Fake::new(vec![submitted(value)]).again(&[true]);
        let e = if run_review {
            review(&mut f, render, NONE)
        } else {
            ask(&mut f, render, 1, NONE)
        }
        .unwrap_err();
        assert!(matches!(e, FlowError::Answer(_)), "{value}");
        assert_eq!(e.exit_code(), 1);
        assert_eq!(
            f.calls,
            [
                "open p1",
                "signal_waiting",
                "poll p1",
                "close_overlay p1",
                "close p1",
                "clear_waiting"
            ],
            "{value}"
        );
    }
}

#[test]
fn review_done_true_is_reviewed() {
    let mut f = Fake::new(vec![
        PageState::Open,
        submitted(r#"{"done":true,"notes":[{"at":"L1","note":"n"}]}"#),
    ]);
    let o = review(&mut f, render, NONE).unwrap();
    assert_eq!(
        o,
        Outcome::Reviewed {
            notes: vec![note("L1", "n")]
        }
    );
    assert_eq!(o.exit_code(), 0);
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
        fn ask_again(&mut self) -> bool {
            unreachable!()
        }
    }
    for run_review in [false, true] {
        let mut p = Bad { calls: Vec::new() };
        let e = if run_review {
            review(&mut p, render, NONE)
        } else {
            ask(&mut p, render, 1, NONE)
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

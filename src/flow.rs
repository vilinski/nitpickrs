//! The ask and review flow: open a page, poll until the human answers or the time is up.
//!
//! At the timeout the flow closes the overlay, so a forgotten page never blocks the overlay slot.

use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::answer::{AnswerError, Outcome, parse_review, parse_submitted};
use crate::presenter::{PageState, PresentError, Presenter};

/// Parses the value that a page submits into an outcome.
type Parse = fn(&str) -> Result<Outcome, AnswerError>;

/// Why `ask` or `review` ended without an outcome.
#[derive(Debug, thiserror::Error)]
pub enum FlowError {
    /// The page could not be shown or read.
    #[error(transparent)]
    Present(#[from] PresentError),
    /// The page submitted a value that is not a valid answer.
    #[error(transparent)]
    Answer(#[from] AnswerError),
}

impl FlowError {
    /// Process exit code: the code of the presenter error, or 1 for an invalid answer.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::Present(e) => e.exit_code(),
            Self::Answer(_) => 1,
        }
    }
}

/// Opens the page and waits for the answer.
///
/// # Errors
///
/// Returns [`FlowError`] when the page cannot be opened or read, or when its answer is invalid.
pub fn ask(
    p: &mut impl Presenter,
    html: &str,
    timeout: Duration,
    interval: Duration,
) -> Result<Outcome, FlowError> {
    open_and_wait(p, html, timeout, interval, parse_answered)
}

/// Opens the review page and waits for the notes of the human.
///
/// `timeout` is the time for the whole command. The page closes 5 seconds before it
/// (see [`close_after`]), so the command ends before the shell limit of the caller.
///
/// # Errors
///
/// Returns [`FlowError`] when the page cannot be opened or read, or when its value is invalid.
pub fn review(
    p: &mut impl Presenter,
    html: &str,
    timeout: Duration,
    interval: Duration,
) -> Result<Outcome, FlowError> {
    open_and_wait(p, html, close_after(timeout), interval, parse_review)
}

/// The time after which `review` closes the page: 5 seconds before `timeout`,
/// or a quarter of `timeout` earlier when that is less.
fn close_after(timeout: Duration) -> Duration {
    timeout.saturating_sub(Duration::from_secs(5).min(timeout / 4))
}

/// Parses the value of an `ask` page.
fn parse_answered(value: &str) -> Result<Outcome, AnswerError> {
    parse_submitted(value).map(|a| Outcome::Answered { a })
}

/// Opens the page and waits for its submitted value, which `parse` turns into an outcome.
fn open_and_wait(
    p: &mut impl Presenter,
    html: &str,
    timeout: Duration,
    interval: Duration,
    parse: Parse,
) -> Result<Outcome, FlowError> {
    let page = p.open(html)?;
    wait_page(p, &page, timeout, interval, parse)
}

/// Polls a page at least once, then until `timeout` has passed.
///
/// `parse` turns the submitted value into an outcome.
/// A submitted page is parsed first, then its overlay is closed, then its temp files are removed.
/// This also happens when the submitted value is invalid, because the human is done.
/// A dismissed page is already closed, so only its temp files are removed.
/// When the time is up, the overlay is closed, the page is polled one last time
/// and the temp files are removed. The result is [`Outcome::Timeout`] without notes,
/// or the parsed outcome when that last poll shows a valid submitted value.
///
/// # Errors
///
/// Returns [`FlowError`] when the page cannot be read, or when its answer is invalid.
fn wait_page(
    p: &mut impl Presenter,
    page: &str,
    timeout: Duration,
    interval: Duration,
    parse: Parse,
) -> Result<Outcome, FlowError> {
    let start = Instant::now();
    loop {
        match p.poll(page)? {
            PageState::Submitted(value) => {
                let outcome = parse(&value);
                p.close_overlay(page);
                p.close(page);
                return Ok(outcome?);
            }
            PageState::Dismissed => {
                p.close(page);
                return Ok(Outcome::Dismissed);
            }
            PageState::Open => {}
        }
        if start.elapsed() >= timeout {
            return Ok(time_up(p, page, parse));
        }
        sleep(interval);
    }
}

/// Closes the page at the timeout and reads it one last time.
///
/// The human may have sent a value just before the close, so a valid value still counts.
/// Every other result is `Timeout` without notes. This includes `Dismissed`: the terminal
/// reports a page that we closed ourselves as dismissed, and that is not a decision of the human.
fn time_up(p: &mut impl Presenter, page: &str, parse: Parse) -> Outcome {
    p.close_overlay(page);
    let last = p.poll(page);
    p.close(page);
    let empty = || Outcome::Timeout { notes: Vec::new() };
    match last {
        Ok(PageState::Submitted(value)) => parse(&value).unwrap_or_else(|_| empty()),
        _ => empty(),
    }
}

#[cfg(test)]
mod tests {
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
                "poll p1",
                "poll p1",
                "poll p1",
                "close_overlay p1",
                "close p1"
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
            ["open", "poll p1", "poll p1", "close_overlay p1", "close p1"]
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
        assert_eq!(f.calls, ["open", "poll p1", "close_overlay p1", "close p1"]);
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
    fn open_error_is_returned() {
        struct Bad;
        impl Presenter for Bad {
            fn open(&mut self, _: &str) -> Result<String, PresentError> {
                Err(PresentError::Unavailable("taken".into()))
            }
            fn poll(&mut self, _: &str) -> Result<PageState, PresentError> {
                unreachable!()
            }
            fn close_overlay(&mut self, _: &str) {}
            fn close(&mut self, _: &str) {}
        }
        let e = ask(&mut Bad, "x", NONE, NONE).unwrap_err();
        assert!(matches!(
            &e,
            FlowError::Present(PresentError::Unavailable(m)) if m == "taken"
        ));
        assert_eq!(e.exit_code(), 3);
    }
}

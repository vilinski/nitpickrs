//! The ask and wait flow: open a page, poll until the human answers or the time is up.

use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::answer::{AnswerError, Outcome, parse_submitted};
use crate::presenter::{PageState, PresentError, Presenter};

/// Why `ask` or `wait` ended without an outcome.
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
    let page = p.open(html)?;
    wait_page(p, &page, timeout, interval)
}

/// Polls a page at least once, then until `timeout` has passed.
///
/// A submitted page is parsed first, then its overlay is closed, then its temp files are removed.
/// This also happens when the submitted value is invalid, because the human is done.
/// A dismissed page is already closed, so only its temp files are removed.
/// `Pending` leaves the page open for a later `wait`.
///
/// # Errors
///
/// Returns [`FlowError`] when the page cannot be read, or when its answer is invalid.
pub fn wait_page(
    p: &mut impl Presenter,
    page: &str,
    timeout: Duration,
    interval: Duration,
) -> Result<Outcome, FlowError> {
    let start = Instant::now();
    loop {
        match p.poll(page)? {
            PageState::Submitted(value) => {
                let answer = parse_submitted(&value);
                p.close_overlay(page);
                p.close(page);
                return Ok(Outcome::Answered { a: answer? });
            }
            PageState::Dismissed => {
                p.close(page);
                return Ok(Outcome::Dismissed);
            }
            PageState::Open => {}
        }
        if start.elapsed() >= timeout {
            return Ok(Outcome::Pending {
                page: page.to_string(),
            });
        }
        sleep(interval);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct Fake {
        states: VecDeque<PageState>,
        calls: Vec<String>,
    }

    impl Fake {
        fn new(states: Vec<PageState>) -> Self {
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
            Ok(self.states.pop_front().unwrap_or(PageState::Open))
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
            wait_page(&mut f, "p1", LONG, NONE).unwrap(),
            Outcome::Dismissed
        );
        assert_eq!(closes(&f), 1);
        assert_eq!(overlay_closes(&f), 0);
    }

    #[test]
    fn pending_at_timeout_zero_polls_once_and_does_not_close() {
        let mut f = Fake::new(vec![]);
        assert_eq!(
            wait_page(&mut f, "p1", NONE, NONE).unwrap(),
            Outcome::Pending { page: "p1".into() }
        );
        assert_eq!(f.calls, ["poll p1"]);
        assert_eq!(overlay_closes(&f), 0);
    }

    #[test]
    fn answer_at_timeout_zero_is_still_seen() {
        let mut f = Fake::new(vec![PageState::Submitted(r#"{"q1":[]}"#.into())]);
        let o = wait_page(&mut f, "p1", NONE, NONE).unwrap();
        assert!(matches!(o, Outcome::Answered { .. }));
        assert_eq!(closes(&f), 1);
    }

    #[test]
    fn invalid_submitted_value_is_failed_and_closes() {
        let mut f = Fake::new(vec![PageState::Submitted("not json".into())]);
        let e = wait_page(&mut f, "p1", LONG, NONE).unwrap_err();
        assert!(matches!(e, FlowError::Answer(_)));
        assert_eq!(e.exit_code(), 1);
        assert_eq!(overlay_closes(&f), 1);
        assert_eq!(closes(&f), 1);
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

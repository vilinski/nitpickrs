//! The ask and review flow: open a page, poll until the human answers or the time is up.
//!
//! At the timeout the flow closes the overlay, so a forgotten page never blocks the overlay slot.
//! While the page is open, the session shows the status `blocked`.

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
///
/// After the page opened, the session shows the status `blocked`. The earlier status comes back
/// on every end, also after an error. When the page cannot be opened, no status is touched.
fn open_and_wait(
    p: &mut impl Presenter,
    html: &str,
    timeout: Duration,
    interval: Duration,
    parse: Parse,
) -> Result<Outcome, FlowError> {
    let page = p.open(html)?;
    p.signal_waiting();
    let result = wait_page(p, &page, timeout, interval, parse);
    p.clear_waiting();
    result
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
mod tests;

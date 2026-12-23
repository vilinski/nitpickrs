//! The ask and review flow: open a page, poll until the human answers or the page sends its value.
//!
//! The page owns the countdown: it sends a timeout value at the end of the time.
//! The program has no timer of its own; the agent sets its own shell limit.
//! When the human had started a text, a dialog asks to open the page again with that text.
//! While a page is open, the session shows the status `blocked`.

use std::thread::sleep;
use std::time::Duration;

use crate::answer::{AnswerError, Outcome, Submit, parse_ask, parse_review};
use crate::presenter::{PageState, PresentError, Presenter};

/// Parses the value that a page submits.
type Parse<'a> = &'a dyn Fn(&str) -> Result<Submit, AnswerError>;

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

/// Opens the ask page and waits for the answer. The page has `questions` questions.
///
/// `render` makes the page. It gets `None` for the first page and the kept answer
/// for a page that opens again after the end of the time.
///
/// # Errors
///
/// Returns [`FlowError`] when a page cannot be opened or read, or when its answer is invalid.
pub fn ask(
    p: &mut impl Presenter,
    render: impl Fn(Option<&str>) -> String,
    questions: usize,
    interval: Duration,
) -> Result<Outcome, FlowError> {
    run(p, &render, interval, &|value| parse_ask(value, questions))
}

/// Opens the review page and waits for the notes of the human.
///
/// `render` makes the page. It gets `None` for the first page and the kept notes
/// for a page that opens again after the end of the time.
///
/// # Errors
///
/// Returns [`FlowError`] when a page cannot be opened or read, or when its value is invalid.
pub fn review(
    p: &mut impl Presenter,
    render: impl Fn(Option<&str>) -> String,
    interval: Duration,
) -> Result<Outcome, FlowError> {
    run(p, &render, interval, &parse_review)
}

/// Opens the first page, then runs the rounds.
///
/// After the first page opened, the session shows the status `blocked`. The earlier status
/// comes back on every end, also after an error. When the first page cannot be opened,
/// no status is touched.
fn run(
    p: &mut impl Presenter,
    render: &impl Fn(Option<&str>) -> String,
    interval: Duration,
    parse: Parse<'_>,
) -> Result<Outcome, FlowError> {
    let page = p.open(&render(None))?;
    p.signal_waiting();
    let result = rounds(p, render, page, interval, parse);
    p.clear_waiting();
    result
}

/// Waits for each page. When the time ended with a started text and the human
/// clicks Yes in the dialog, a new page opens with the kept text and the full time.
fn rounds(
    p: &mut impl Presenter,
    render: &impl Fn(Option<&str>) -> String,
    mut page: String,
    interval: Duration,
    parse: Parse<'_>,
) -> Result<Outcome, FlowError> {
    loop {
        let submit = wait_page(p, &page, interval, parse)?;
        match submit.kept {
            Some(kept) if p.ask_again() => match p.open(&render(Some(&kept))) {
                Ok(next) => page = next,
                Err(error) if matches!(&submit.outcome, Outcome::Timeout { notes } if !notes.is_empty()) =>
                {
                    eprintln!(
                        "nitpickrs: cannot reopen review: {error}. Returning the captured notes."
                    );
                    return Ok(submit.outcome);
                }
                Err(error) => return Err(error.into()),
            },
            _ => return Ok(submit.outcome),
        }
    }
}

/// Polls a page until the human or the page sends a value, or the human closes the page.
///
/// A submitted page is parsed first, then its overlay is closed, then its temp files are removed.
/// This also happens when the submitted value is invalid, because the human is done.
/// A dismissed page is already closed, so only its temp files are removed.
///
/// # Errors
///
/// Returns [`FlowError`] when the page cannot be read, or when its value is invalid.
fn wait_page(
    p: &mut impl Presenter,
    page: &str,
    interval: Duration,
    parse: Parse<'_>,
) -> Result<Submit, FlowError> {
    loop {
        let state = p.poll(page).inspect_err(|_| {
            p.close_overlay(page);
            p.close(page);
        })?;
        match state {
            PageState::Submitted(value) => {
                let submit = if value == r#"{"failed":true}"# {
                    Err(FlowError::Present(PresentError::Failed(
                        "terminal rejected the page answer three times".into(),
                    )))
                } else {
                    parse(&value).map_err(FlowError::Answer)
                };
                p.close_overlay(page);
                p.close(page);
                return submit;
            }
            PageState::Dismissed => {
                p.close(page);
                return Ok(Submit::done(Outcome::Dismissed));
            }
            PageState::Open => sleep(interval),
        }
    }
}

#[cfg(test)]
mod tests;

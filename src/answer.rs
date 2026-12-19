//! The answer of the human and its mapping to the output JSON of `ask` and `review`.

use serde::{Deserialize, Serialize};

/// The answer that the page submits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    /// The ids of the selected options, in page order. Empty when only a note was sent.
    pub q1: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    /// The free note of the human.
    pub note: Option<String>,
}

/// The submitted value is not a valid answer.
#[derive(Debug, thiserror::Error)]
#[error("invalid answer value: {0}")]
pub struct AnswerError(#[from] serde_json::Error);

/// Parses the value string that the page submits.
///
/// A note that is empty or only whitespace becomes `None`.
/// The ids are not checked against the options.
///
/// # Errors
///
/// Returns [`AnswerError`] when the value is not JSON of the shape `{"q1":[...],"note":"..."}`.
pub fn parse_submitted(value: &str) -> Result<Answer, AnswerError> {
    let mut a: Answer = serde_json::from_str(value)?;
    if a.note.as_deref().is_some_and(|n| n.trim().is_empty()) {
        a.note = None;
    }
    Ok(a)
}

/// One remark of the human about a place in the reviewed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    /// The address of a block of the file, for example `h2:Rollout/p3` (see the plan, "Block addresses").
    pub at: String,
    /// The selected text, when the human selected text and did not pick a whole block.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub quote: Option<String>,
    /// The remark of the human.
    pub note: String,
}

/// A parsed value of a page: the outcome, and the text to keep when the time ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Submit {
    /// The outcome of this page.
    pub outcome: Outcome,
    /// Set only when the time ended while the human had started a text.
    /// It is JSON for the `data-kept` attribute of the next page.
    pub kept: Option<String>,
}

impl Submit {
    /// An outcome without kept text.
    #[must_use]
    pub const fn done(outcome: Outcome) -> Self {
        Self {
            outcome,
            kept: None,
        }
    }
}

/// The value that the review page submits.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    /// True when the human pressed Send, false when the page sent its notes itself:
    /// at the end of the countdown, after the idle time or at the hard limit.
    done: bool,
    notes: Vec<Note>,
    /// The index of the note that the human was still writing when the time ended.
    #[serde(default)]
    draft: Option<usize>,
    /// Original text for Cancel after the user resumes an edit.
    previous: Option<String>,
}

/// Parses the value string that the review page submits.
///
/// A note whose text is empty or only whitespace is dropped.
/// A quote that is blank becomes `None`. The addresses are not checked.
/// `done: true` gives [`Outcome::Reviewed`], `done: false` gives [`Outcome::Timeout`] with the notes.
/// With `done: false` and a `draft` that points to a note with text, [`Submit::kept`]
/// holds all notes and the draft index.
///
/// # Errors
///
/// Returns [`AnswerError`] when the value is not JSON of the shape `{"done":true,"notes":[...]}`.
pub fn parse_review(value: &str) -> Result<Submit, AnswerError> {
    let r: Review = serde_json::from_str(value)?;
    let draft = r
        .draft
        .filter(|&i| !r.done && r.notes.get(i).is_some_and(|n| !n.note.trim().is_empty()));
    let kept = draft
        .map(|i| {
            let mut data = serde_json::json!({ "notes": &r.notes, "draft": i });
            if let Some(text) = r.previous {
                data["previous"] = text.into();
            }
            serde_json::to_string(&data)
        })
        .transpose()?;
    let notes = r
        .notes
        .into_iter()
        .enumerate()
        .filter(|(_, n)| !n.note.trim().is_empty())
        .map(|(i, mut n)| {
            if Some(i) == draft {
                n.note = n.note.trim().to_owned();
            }
            if n.quote.as_deref().is_some_and(|q| q.trim().is_empty()) {
                n.quote = None;
            }
            n
        })
        .collect();
    let outcome = if r.done {
        Outcome::Reviewed { notes }
    } else {
        Outcome::Timeout { notes }
    };
    Ok(Submit { outcome, kept })
}

/// The value that the ask page submits: an answer, or the end of the time.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskValue {
    /// True when the page sent the value at the end of the time.
    #[serde(default)]
    timeout: bool,
    q1: Vec<String>,
    #[serde(default)]
    note: Option<String>,
}

/// Parses the value string that the ask page submits.
///
/// An answer gives [`Outcome::Answered`], as [`parse_submitted`] does.
/// `"timeout":true` gives [`Outcome::Timeout`]. When the note has text,
/// [`Submit::kept`] holds the selection and the note.
///
/// # Errors
///
/// Returns [`AnswerError`] when the value is not JSON of the shape
/// `{"q1":[...],"note":"..."}`, with an optional `"timeout":true`.
pub fn parse_ask(value: &str) -> Result<Submit, AnswerError> {
    let v: AskValue = serde_json::from_str(value)?;
    let note = v.note.filter(|n| !n.trim().is_empty());
    if !v.timeout {
        return Ok(Submit::done(Outcome::Answered {
            a: Answer { q1: v.q1, note },
        }));
    }
    let kept = note
        .map(|n| serde_json::to_string(&serde_json::json!({ "q1": v.q1, "note": n })))
        .transpose()?;
    Ok(Submit {
        outcome: Outcome::Timeout { notes: Vec::new() },
        kept,
    })
}

/// The result of `ask` or `review`.
///
/// It serializes to the output JSON: the variant name is the `status` field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Outcome {
    /// The human sent an answer.
    Answered {
        /// The answer.
        a: Answer,
    },
    /// The human closed the page without an answer.
    Dismissed,
    /// The human sent the review. An empty list means no remarks.
    Reviewed {
        /// The notes, in the order of the page.
        notes: Vec<Note>,
    },
    /// The time was up. The command closed the page.
    ///
    /// For `ask` the list is always empty and is left out of the JSON.
    Timeout {
        /// The notes that the review page sent itself, before the deadline or after the idle time.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        notes: Vec<Note>,
    },
}

impl Outcome {
    /// Compact JSON, one line.
    ///
    /// # Errors
    ///
    /// Returns the error of `serde_json` when the outcome cannot be serialized.
    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string(self)
    }

    /// Process exit code: 0 answered or reviewed, 2 dismissed, 4 timeout.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::Answered { .. } | Self::Reviewed { .. } => 0,
            Self::Dismissed => 2,
            Self::Timeout { .. } => 4,
        }
    }
}

#[cfg(test)]
mod tests;

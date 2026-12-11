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

/// The value that the review page submits.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    /// True when the human pressed Send, false when the page sent its notes itself:
    /// shortly before the deadline, or after the idle time (then the list can be empty).
    done: bool,
    notes: Vec<Note>,
}

/// Parses the value string that the review page submits.
///
/// A note whose text is empty or only whitespace is dropped.
/// A quote that is blank becomes `None`. The addresses are not checked.
/// `done: true` gives [`Outcome::Reviewed`], `done: false` gives [`Outcome::Timeout`] with the notes.
///
/// # Errors
///
/// Returns [`AnswerError`] when the value is not JSON of the shape `{"done":true,"notes":[...]}`.
pub fn parse_review(value: &str) -> Result<Outcome, AnswerError> {
    let r: Review = serde_json::from_str(value)?;
    let notes = r
        .notes
        .into_iter()
        .filter(|n| !n.note.trim().is_empty())
        .map(|mut n| {
            if n.quote.as_deref().is_some_and(|q| q.trim().is_empty()) {
                n.quote = None;
            }
            n
        })
        .collect();
    Ok(if r.done {
        Outcome::Reviewed { notes }
    } else {
        Outcome::Timeout { notes }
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
mod tests {
    use super::*;

    fn answer(note: Option<&str>) -> Answer {
        Answer {
            q1: vec!["redis".into()],
            note: note.map(String::from),
        }
    }

    fn note(at: &str, quote: Option<&str>, text: &str) -> Note {
        Note {
            at: at.into(),
            quote: quote.map(String::from),
            note: text.into(),
        }
    }

    #[test]
    fn answered_json_with_note() {
        let o = Outcome::Answered {
            a: answer(Some("only prod")),
        };
        assert_eq!(
            o.to_json().unwrap(),
            r#"{"status":"answered","a":{"q1":["redis"],"note":"only prod"}}"#
        );
    }

    #[test]
    fn answered_json_without_note() {
        let o = Outcome::Answered { a: answer(None) };
        assert_eq!(
            o.to_json().unwrap(),
            r#"{"status":"answered","a":{"q1":["redis"]}}"#
        );
    }

    #[test]
    fn dismissed_json() {
        assert_eq!(
            Outcome::Dismissed.to_json().unwrap(),
            r#"{"status":"dismissed"}"#
        );
    }

    #[test]
    fn timeout_json() {
        assert_eq!(
            Outcome::Timeout { notes: vec![] }.to_json().unwrap(),
            r#"{"status":"timeout"}"#
        );
    }

    #[test]
    fn reviewed_json_with_and_without_quote() {
        let o = Outcome::Reviewed {
            notes: vec![
                note("h2:Plan/p3", Some("the text"), "why?"),
                note("h2:Plan/li2", None, "ok?"),
            ],
        };
        assert_eq!(
            o.to_json().unwrap(),
            concat!(
                r#"{"status":"reviewed","notes":["#,
                r#"{"at":"h2:Plan/p3","quote":"the text","note":"why?"},"#,
                r#"{"at":"h2:Plan/li2","note":"ok?"}]}"#
            )
        );
    }

    #[test]
    fn empty_review_writes_empty_notes() {
        assert_eq!(
            Outcome::Reviewed { notes: vec![] }.to_json().unwrap(),
            r#"{"status":"reviewed","notes":[]}"#
        );
    }

    #[test]
    fn timeout_json_with_notes() {
        let o = Outcome::Timeout {
            notes: vec![note("h2:Plan/p1", Some("q"), "n"), note("p2", None, "m")],
        };
        assert_eq!(
            o.to_json().unwrap(),
            concat!(
                r#"{"status":"timeout","notes":["#,
                r#"{"at":"h2:Plan/p1","quote":"q","note":"n"},"#,
                r#"{"at":"p2","note":"m"}]}"#
            )
        );
    }

    #[test]
    fn parses_note() {
        let a = parse_submitted(r#"{"q1":["redis","pg"],"note":"x"}"#).unwrap();
        assert_eq!(a.q1, vec!["redis", "pg"]);
        assert_eq!(a.note.as_deref(), Some("x"));
    }

    #[test]
    fn empty_selection_is_valid() {
        let a = parse_submitted(r#"{"q1":[],"note":"just a note"}"#).unwrap();
        assert_eq!(a.q1, [] as [String; 0]);
    }

    #[test]
    fn blank_note_dropped() {
        for v in [
            r#"{"q1":["a"],"note":""}"#,
            r#"{"q1":["a"],"note":"  \n\t "}"#,
        ] {
            assert_eq!(parse_submitted(v).unwrap().note, None, "{v}");
        }
    }

    #[test]
    fn unknown_field_rejected() {
        assert!(parse_submitted(r#"{"q1":["a"],"q2":["b"]}"#).is_err());
    }

    #[test]
    fn missing_q1_rejected() {
        assert!(parse_submitted(r#"{"note":"x"}"#).is_err());
    }

    #[test]
    fn wrong_types_rejected() {
        assert!(parse_submitted(r#"{"q1":"redis"}"#).is_err());
        assert!(parse_submitted(r#"{"q1":["a"],"note":5}"#).is_err());
        assert!(parse_submitted("not json").is_err());
    }

    #[test]
    fn parses_done_review() {
        let o = parse_review(
            r#"{"done":true,"notes":[{"at":"h2:A/p1","quote":"q","note":"n"},{"at":"p2","note":"m"}]}"#,
        )
        .unwrap();
        assert_eq!(
            o,
            Outcome::Reviewed {
                notes: vec![note("h2:A/p1", Some("q"), "n"), note("p2", None, "m")]
            }
        );
    }

    #[test]
    fn parses_review_at_the_deadline() {
        let o = parse_review(r#"{"done":false,"notes":[{"at":"h2:A/p1","note":"n"}]}"#).unwrap();
        assert_eq!(
            o,
            Outcome::Timeout {
                notes: vec![note("h2:A/p1", None, "n")]
            }
        );
    }

    #[test]
    fn parses_empty_review() {
        assert_eq!(
            parse_review(r#"{"done":true,"notes":[]}"#).unwrap(),
            Outcome::Reviewed { notes: vec![] }
        );
        assert_eq!(
            parse_review(r#"{"done":false,"notes":[]}"#).unwrap(),
            Outcome::Timeout { notes: vec![] }
        );
    }

    #[test]
    fn blank_note_dropped_and_blank_quote_removed() {
        let o = parse_review(
            r#"{"done":true,"notes":[
                {"at":"p1","note":""},
                {"at":"p2","note":" \n\t "},
                {"at":"p3","quote":"  ","note":"keep"},
                {"at":"p4","quote":"","note":"keep too"}]}"#,
        )
        .unwrap();
        assert_eq!(
            o,
            Outcome::Reviewed {
                notes: vec![note("p3", None, "keep"), note("p4", None, "keep too")]
            }
        );
    }

    #[test]
    fn review_missing_or_unknown_field_rejected() {
        for v in [
            r#"{"notes":[]}"#,
            r#"{"done":true}"#,
            r#"{"done":true,"notes":[],"extra":1}"#,
            r#"{"done":true,"notes":[{"at":"p1"}]}"#,
            r#"{"done":true,"notes":[{"note":"n"}]}"#,
            r#"{"done":true,"notes":[{"at":"p1","note":"n","x":1}]}"#,
            r#"{"done":"yes","notes":[]}"#,
            "not json",
        ] {
            assert!(parse_review(v).is_err(), "{v}");
        }
    }

    #[test]
    fn exit_codes() {
        assert_eq!(Outcome::Answered { a: answer(None) }.exit_code(), 0);
        assert_eq!(Outcome::Dismissed.exit_code(), 2);
        assert_eq!(Outcome::Timeout { notes: vec![] }.exit_code(), 4);
        assert_eq!(Outcome::Reviewed { notes: vec![] }.exit_code(), 0);
        let notes = vec![note("p1", None, "x")];
        assert_eq!(
            Outcome::Reviewed {
                notes: notes.clone()
            }
            .exit_code(),
            0
        );
        assert_eq!(Outcome::Timeout { notes }.exit_code(), 4);
    }
}

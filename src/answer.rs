//! The answer of the human and its mapping to the output JSON of `ask` and `wait`.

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

/// The result of `ask` or `wait`.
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
    /// The page is still open.
    Pending {
        /// The page id for a later `wait`.
        page: String,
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

    /// Process exit code: 0 answered, 2 dismissed, 4 pending.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::Answered { .. } => 0,
            Self::Dismissed => 2,
            Self::Pending { .. } => 4,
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
    fn pending_json() {
        let o = Outcome::Pending { page: "p7".into() };
        assert_eq!(o.to_json().unwrap(), r#"{"status":"pending","page":"p7"}"#);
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
    fn exit_codes() {
        assert_eq!(Outcome::Answered { a: answer(None) }.exit_code(), 0);
        assert_eq!(Outcome::Dismissed.exit_code(), 2);
        assert_eq!(Outcome::Pending { page: "p".into() }.exit_code(), 4);
    }
}

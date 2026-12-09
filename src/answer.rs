//! The answer of the human and its mapping to the output JSON of `ask` and `wait`.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The answer that the page submits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub q1: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub note: Option<String>,
}

/// The submitted value is not a valid answer.
#[derive(Debug)]
pub struct AnswerError(serde_json::Error);

impl fmt::Display for AnswerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid answer value: {}", self.0)
    }
}

impl std::error::Error for AnswerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

/// Parses the value string that the page submits.
///
/// A note that is empty or only whitespace becomes `None`.
/// The ids are not checked against the options.
pub fn parse_submitted(value: &str) -> Result<Answer, AnswerError> {
    let mut a: Answer = serde_json::from_str(value).map_err(AnswerError)?;
    if a.note.as_deref().is_some_and(|n| n.trim().is_empty()) {
        a.note = None;
    }
    Ok(a)
}

/// The result of `ask` or `wait`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Answered(Answer),
    Dismissed,
    Pending { page: String },
}

#[derive(Serialize)]
struct AnsweredOut<'a> {
    status: &'static str,
    a: &'a Answer,
}

#[derive(Serialize)]
struct StatusOut {
    status: &'static str,
}

#[derive(Serialize)]
struct PendingOut<'a> {
    status: &'static str,
    page: &'a str,
}

impl Outcome {
    /// Compact JSON, one line.
    pub fn to_json(&self) -> String {
        let r = match self {
            Outcome::Answered(a) => serde_json::to_string(&AnsweredOut {
                status: "answered",
                a,
            }),
            Outcome::Dismissed => serde_json::to_string(&StatusOut {
                status: "dismissed",
            }),
            Outcome::Pending { page } => serde_json::to_string(&PendingOut {
                status: "pending",
                page,
            }),
        };
        r.expect("serializing plain structs cannot fail")
    }

    /// Process exit code: 0 answered, 2 dismissed, 4 pending.
    pub fn exit_code(&self) -> i32 {
        match self {
            Outcome::Answered(_) => 0,
            Outcome::Dismissed => 2,
            Outcome::Pending { .. } => 4,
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
        let o = Outcome::Answered(answer(Some("only prod")));
        assert_eq!(
            o.to_json(),
            r#"{"status":"answered","a":{"q1":["redis"],"note":"only prod"}}"#
        );
    }

    #[test]
    fn answered_json_without_note() {
        let o = Outcome::Answered(answer(None));
        assert_eq!(o.to_json(), r#"{"status":"answered","a":{"q1":["redis"]}}"#);
    }

    #[test]
    fn dismissed_json() {
        assert_eq!(Outcome::Dismissed.to_json(), r#"{"status":"dismissed"}"#);
    }

    #[test]
    fn pending_json() {
        let o = Outcome::Pending { page: "p7".into() };
        assert_eq!(o.to_json(), r#"{"status":"pending","page":"p7"}"#);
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
        assert!(a.q1.is_empty());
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
        assert_eq!(Outcome::Answered(answer(None)).exit_code(), 0);
        assert_eq!(Outcome::Dismissed.exit_code(), 2);
        assert_eq!(Outcome::Pending { page: "p".into() }.exit_code(), 4);
    }
}

//! Unit tests of the answer values and the output JSON.

use super::*;

/// Parses the answer of a page with 1 question.
fn parse_submitted(value: &str) -> Result<Answer, AnswerError> {
    parse_ask(value, 1).map(|s| match s.outcome {
        Outcome::Answered { a } => a,
        other => panic!("no answer: {other:?}"),
    })
}

fn answer(note: Option<&str>) -> Answer {
    Answer {
        selected: vec![vec!["redis".into()]],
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
fn timeout_json() {
    assert_eq!(
        Outcome::Timeout.to_json().unwrap(),
        r#"{"status":"timeout"}"#
    );
}

#[test]
fn parses_note() {
    let a = parse_submitted(r#"{"q1":["redis","pg"],"note":"x"}"#).unwrap();
    assert_eq!(a.selected, [["redis", "pg"]]);
    assert_eq!(a.note.as_deref(), Some("x"));
}

#[test]
fn empty_selection_is_valid() {
    let a = parse_submitted(r#"{"q1":[],"note":"just a note"}"#).unwrap();
    assert_eq!(a.selected, [[] as [String; 0]]);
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
    assert_eq!(Outcome::Timeout.exit_code(), 4);
}

#[test]
fn ask_answer_parses_as_before() {
    let s = parse_ask(r#"{"q1":["redis"],"note":"  "}"#, 1).unwrap();
    assert_eq!(s, Submit::done(Outcome::Answered { a: answer(None) }));
    let s = parse_ask(r#"{"q1":["redis"],"note":"x","timeout":false}"#, 1).unwrap();
    assert_eq!(
        s,
        Submit::done(Outcome::Answered {
            a: answer(Some("x"))
        })
    );
}

#[test]
fn ask_timeout_with_text_keeps_the_answer() {
    let s = parse_ask(r#"{"timeout":true,"q1":["b"],"note":"half a thought"}"#, 1).unwrap();
    assert_eq!(s.outcome, Outcome::Timeout);
    assert_eq!(s.outcome.exit_code(), 4);
    assert_eq!(
        s.kept.as_deref(),
        Some(r#"{"note":"half a thought","q1":["b"]}"#)
    );
}

#[test]
fn ask_timeout_without_text_keeps_nothing() {
    for v in [
        r#"{"timeout":true,"q1":["b"]}"#,
        r#"{"timeout":true,"q1":[],"note":" \n "}"#,
    ] {
        assert_eq!(
            parse_ask(v, 1).unwrap(),
            Submit::done(Outcome::Timeout),
            "{v}"
        );
    }
}

#[test]
fn ask_value_with_unknown_or_wrong_fields_is_rejected() {
    for v in [
        r#"{"timeout":true}"#,
        r#"{"timeout":"yes","q1":[]}"#,
        r#"{"timeout":true,"q1":[],"x":1}"#,
        "not json",
    ] {
        assert!(parse_ask(v, 1).is_err(), "{v}");
    }
}

#[test]
fn an_answer_has_a_list_for_each_question() {
    let s = parse_ask(r#"{"q2":[],"note":"n","q1":["a","b"]}"#, 2).unwrap();
    assert_eq!(
        s.outcome.to_json().unwrap(),
        r#"{"status":"answered","a":{"q1":["a","b"],"q2":[],"note":"n"}}"#
    );
    for bad in [
        r#"{"q1":["a"]}"#,
        r#"{"q1":["a"],"q3":["b"]}"#,
        r#"{"q1":["a"],"q2":[],"q3":[]}"#,
        r#"{"q1":["a"],"q2":"b"}"#,
    ] {
        assert!(parse_ask(bad, 2).is_err(), "{bad}");
    }
}

#[test]
fn the_end_of_the_time_keeps_all_questions() {
    let s = parse_ask(r#"{"timeout":true,"q1":["b"],"q2":["c"],"note":"x"}"#, 2).unwrap();
    assert_eq!(
        s.kept.as_deref(),
        Some(r#"{"note":"x","q1":["b"],"q2":["c"]}"#)
    );
    // A selection alone does not open the page again, as with 1 question.
    let s = parse_ask(r#"{"timeout":true,"q1":["b"],"q2":["c"]}"#, 2).unwrap();
    assert_eq!(s.kept, None);
}

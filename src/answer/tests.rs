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
fn parses_done_review() {
    let o = parse_review(
        r#"{"done":true,"notes":[{"at":"h2:A/p1","quote":"q","note":"n"},{"at":"p2","note":"m"}]}"#,
    )
    .unwrap()
    .outcome;
    assert_eq!(
        o,
        Outcome::Reviewed {
            notes: vec![note("h2:A/p1", Some("q"), "n"), note("p2", None, "m")]
        }
    );
}

#[test]
fn parses_review_at_the_deadline() {
    let o = parse_review(r#"{"done":false,"notes":[{"at":"h2:A/p1","note":"n"}]}"#)
        .unwrap()
        .outcome;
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
        parse_review(r#"{"done":true,"notes":[]}"#).unwrap().outcome,
        Outcome::Reviewed { notes: vec![] }
    );
    assert_eq!(
        parse_review(r#"{"done":false,"notes":[]}"#).unwrap(),
        Submit::done(Outcome::Timeout { notes: vec![] })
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
    .unwrap()
    .outcome;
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

#[test]
fn a_review_draft_at_the_end_of_the_time_keeps_all_notes() {
    let v = r#"{"done":false,"notes":[{"at":"p1","note":"a"},{"at":"p2","quote":"q","note":"half"}],"draft":1}"#;
    let s = parse_review(v).unwrap();
    assert_eq!(
        s.outcome,
        Outcome::Timeout {
            notes: vec![note("p1", None, "a"), note("p2", Some("q"), "half")]
        }
    );
    assert_eq!(
        s.kept.as_deref(),
        Some(
            r#"{"draft":1,"notes":[{"at":"p1","note":"a"},{"at":"p2","note":"half","quote":"q"}]}"#
        )
    );
}

#[test]
fn a_review_draft_keeps_nothing_when_done_blank_or_out_of_range() {
    for v in [
        r#"{"done":true,"notes":[{"at":"p1","note":"a"}],"draft":0}"#,
        r#"{"done":false,"notes":[{"at":"p1","note":" "}],"draft":0}"#,
        r#"{"done":false,"notes":[{"at":"p1","note":"a"}],"draft":1}"#,
        r#"{"done":false,"notes":[{"at":"p1","note":"a"}]}"#,
    ] {
        assert_eq!(parse_review(v).unwrap().kept, None, "{v}");
    }
    assert!(parse_review(r#"{"done":false,"notes":[],"draft":-1}"#).is_err());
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
    assert_eq!(s.outcome, Outcome::Timeout { notes: vec![] });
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
            Submit::done(Outcome::Timeout { notes: vec![] }),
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
fn cancel_can_restore_the_original_text_after_an_edit_times_out() {
    let v = r#"{"done":false,"notes":[{"at":"p1","note":"edited"}],"draft":0,"previous":"saved"}"#;
    let result = parse_review(v).unwrap();
    let kept: serde_json::Value = serde_json::from_str(&result.kept.unwrap()).unwrap();
    assert_eq!(kept["previous"], "saved");
    assert_eq!(kept["notes"][0]["note"], "edited");
    assert_eq!(
        result.outcome.to_json().unwrap(),
        r#"{"status":"timeout","notes":[{"at":"p1","note":"edited"}]}"#
    );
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

//! The page owns the clock and the terminal offers another round.
use super::*;
#[test]
fn a_paused_page_is_not_closed_at_the_deadline() {
    let mut states = vec![PageState::Open; 50];
    states.push(PageState::Dismissed);
    let mut f = Fake::new(states);
    assert_eq!(ask(&mut f, render, 1, NONE).unwrap(), Outcome::Dismissed);
    assert_eq!(f.calls.iter().filter(|c| *c == "poll p1").count(), 51);
    assert!(!f.calls.iter().any(|c| c.starts_with("close_overlay")));
}

#[test]
fn time_up_with_text_and_no_gives_timeout() {
    let mut f = Fake::new(vec![submitted(ASK_TIME_UP_WITH_TEXT)]);
    let o = ask(&mut f, render, 1, NONE).unwrap();
    assert_eq!(o, Outcome::Timeout { notes: vec![] });
    assert_eq!(o.exit_code(), 4);
    assert_eq!(o.to_json().unwrap(), r#"{"status":"timeout"}"#);
    assert_eq!(
        f.calls,
        [
            "open p1",
            "signal_waiting",
            "poll p1",
            "close_overlay p1",
            "close p1",
            "ask_again",
            "clear_waiting"
        ]
    );
}

#[test]
fn time_up_without_text_shows_no_dialog() {
    for (run_review, value) in [
        (false, r#"{"timeout":true,"q1":["b"]}"#),
        (false, r#"{"timeout":true,"q1":[],"note":"  "}"#),
        (true, r#"{"done":false,"notes":[{"at":"L1","note":"a"}]}"#),
        (true, r#"{"done":false,"notes":[]}"#),
    ] {
        let mut f = Fake::new(vec![submitted(value)]).again(&[true]);
        let o = if run_review {
            review(&mut f, render, NONE)
        } else {
            ask(&mut f, render, 1, NONE)
        }
        .unwrap();
        assert_eq!(o.exit_code(), 4, "{value}");
        assert!(!f.calls.iter().any(|c| c == "ask_again"), "{value}");
        assert_eq!(f.pages.len(), 1, "{value}");
    }
}

#[test]
fn time_up_with_text_asks_again_and_yes_reopens_the_page() {
    let mut f = Fake::new(vec![
        submitted(ASK_TIME_UP_WITH_TEXT),
        PageState::Open,
        submitted(r#"{"q1":["b"],"note":"whole"}"#),
    ])
    .again(&[true]);
    let o = ask(&mut f, render, 1, NONE).unwrap();
    let Outcome::Answered { a } = o else {
        panic!("{o:?}")
    };
    assert_eq!(a.note.as_deref(), Some("whole"));
    assert_eq!(f.pages, ["first", r#"[{"note":"half","q1":["b"]}]"#]);
    assert_eq!(
        f.calls,
        [
            "open p1",
            "signal_waiting",
            "poll p1",
            "close_overlay p1",
            "close p1",
            "ask_again",
            "open p2",
            "poll p2",
            "poll p2",
            "close_overlay p2",
            "close p2",
            "clear_waiting"
        ]
    );
}

#[test]
fn review_yes_opens_a_new_round_with_all_notes_and_the_draft() {
    let mut f = Fake::new(vec![
        submitted(REVIEW_TIME_UP_WITH_DRAFT),
        submitted(r#"{"done":true,"notes":[{"at":"L1","note":"a"},{"at":"L2","note":"whole"}]}"#),
    ])
    .again(&[true]);
    let o = review(&mut f, render, NONE).unwrap();
    assert_eq!(
        o,
        Outcome::Reviewed {
            notes: vec![note("L1", "a"), note("L2", "whole")]
        }
    );
    assert_eq!(
        f.pages,
        [
            "first",
            r#"[{"draft":1,"notes":[{"at":"L1","note":"a"},{"at":"L2","note":"half"}]}]"#
        ]
    );
}

#[test]
fn each_round_can_ask_again() {
    let mut f = Fake::new(vec![
        submitted(ASK_TIME_UP_WITH_TEXT),
        submitted(ASK_TIME_UP_WITH_TEXT),
    ])
    .again(&[true, false]);
    let o = ask(&mut f, render, 1, NONE).unwrap();
    assert_eq!(o, Outcome::Timeout { notes: vec![] });
    assert_eq!(f.pages.len(), 2);
    assert_eq!(f.calls.iter().filter(|c| *c == "ask_again").count(), 2);
    assert_eq!(f.calls.iter().filter(|c| *c == "signal_waiting").count(), 1);
    assert_eq!(f.calls.last().map(String::as_str), Some("clear_waiting"));
}

/// No, Escape and the end of the 30 seconds all reach the flow as `false`.
#[test]
fn no_or_no_answer_gives_the_timeout_with_the_notes() {
    let mut f = Fake::new(vec![submitted(REVIEW_TIME_UP_WITH_DRAFT)]).again(&[false]);
    let o = review(&mut f, render, NONE).unwrap();
    assert_eq!(
        o,
        Outcome::Timeout {
            notes: vec![note("L1", "a"), note("L2", "half")]
        }
    );
    assert_eq!(o.exit_code(), 4);
    assert_eq!(f.pages.len(), 1);
    assert!(f.calls.iter().any(|c| c == "ask_again"));
}

#[test]
fn rejected_submission_reports_a_terminal_error_and_closes() {
    let mut f = Fake::new(vec![submitted(r#"{"failed":true}"#)]);
    assert!(matches!(
        review(&mut f, render, NONE),
        Err(FlowError::Present(_))
    ));
    assert!(f.calls.iter().any(|c| c == "close p1"));
}

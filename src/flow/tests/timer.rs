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
    assert_eq!(o, Outcome::Timeout);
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
    for value in [
        r#"{"timeout":true,"q1":["b"]}"#,
        r#"{"timeout":true,"q1":[],"note":"  "}"#,
    ] {
        let mut f = Fake::new(vec![submitted(value)]).again(&[true]);
        let o = ask(&mut f, render, 1, NONE).unwrap();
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
fn each_round_can_ask_again() {
    let mut f = Fake::new(vec![
        submitted(ASK_TIME_UP_WITH_TEXT),
        submitted(ASK_TIME_UP_WITH_TEXT),
    ])
    .again(&[true, false]);
    let o = ask(&mut f, render, 1, NONE).unwrap();
    assert_eq!(o, Outcome::Timeout);
    assert_eq!(f.pages.len(), 2);
    assert_eq!(f.calls.iter().filter(|c| *c == "ask_again").count(), 2);
    assert_eq!(f.calls.iter().filter(|c| *c == "signal_waiting").count(), 1);
    assert_eq!(f.calls.last().map(String::as_str), Some("clear_waiting"));
}

#[test]
fn rejected_submission_reports_a_terminal_error_and_closes() {
    let mut f = Fake::new(vec![submitted(r#"{"failed":true}"#)]);
    assert!(matches!(
        ask(&mut f, render, 1, NONE),
        Err(FlowError::Present(_))
    ));
    assert!(f.calls.iter().any(|c| c == "close p1"));
}

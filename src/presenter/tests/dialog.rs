//! Tests of the ask-again dialog after the end of the time.

use super::*;

fn presenter_for<'a>(
    f: &'a FakeRunner,
    root: &Root,
    terminal: &'static Terminal,
    pane: Option<&str>,
) -> TerminalPresenter<&'a FakeRunner> {
    TerminalPresenter::with_runner(
        terminal,
        "sess1".into(),
        pane.map(str::to_string),
        f,
        root.0.clone(),
    )
}

#[test]
fn the_dialog_call_uses_the_name_table_for_both_terminals() {
    for (terminal, program) in [(&TERMINALS[0], "agtermctl"), (&TERMINALS[1], "ngtermctl")] {
        for pane in [None, Some("pane7")] {
            let root = Root::new("dialogargs");
            let f = FakeRunner::new(vec![ok(r#"{"result":"answered","id":"yes"}"#)]);
            let mut p = presenter_for(&f, &root, terminal, pane);
            assert!(p.ask_again());
            let calls = f.calls.borrow();
            assert_eq!(calls.len(), 1);
            assert_eq!(calls[0].0, program);
            let mut expected: Vec<String> = [
                "ask",
                "open",
                "The time is up",
                "--message",
                "You started a text. Open the page again with your text and the full time?",
                "--button",
                "yes=Yes",
                "--button",
                "no=No",
                "--default",
                "yes",
                "--timeout",
                "30",
                "--target",
                "sess1",
            ]
            .iter()
            .map(ToString::to_string)
            .collect();
            if let Some(id) = pane {
                expected.extend(["--pane-id".to_string(), id.to_string()]);
            }
            assert_eq!(calls[0].1, expected, "{program} {pane:?}");
        }
    }
}

#[test]
fn only_yes_opens_the_page_again() {
    for (reply, yes) in [
        (ok(r#"{"result":"answered","id":"yes"}"#), true),
        (ok(r#"{"result":"answered","id":"no"}"#), false),
        (ok(r#"{"result":"escaped"}"#), false),
        (exit_with(r#"{"result":"cancelled"}"#), false),
        (exit_with(r#"{"result":"answered","id":"yes"}"#), false),
        (ok("not json"), false),
        (fail("no such session"), false),
        (Err(io::Error::from(io::ErrorKind::NotFound)), false),
    ] {
        let root = Root::new("dialogreply");
        let f = FakeRunner::new(vec![reply]);
        let mut p = presenter(&f, &root);
        assert_eq!(p.ask_again(), yes);
    }
}

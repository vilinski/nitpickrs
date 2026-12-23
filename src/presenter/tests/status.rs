//! Tests of the status `blocked` while a page is open (`signal_waiting`, `clear_waiting`).

use super::*;

/// The raw reply of `tree --json` with the session `sess1`, next to another session.
/// `status` is the field of `sess1`; `None` leaves it out, as agterm does for an idle session.
fn tree_with_status(status: Option<&str>) -> String {
    let field = status.map_or(String::new(), |s| format!(r#""status":"{s}","#));
    format!(
        r#"{{"ok":true,"result":{{"tree":{{"workspaces":[{{"id":"ws1","sessions":[{{"id":"other","status":"completed"}},{{"id":"sess1",{field}"title":"zsh","htmlOverlays":[]}}]}}]}}}}}}"#
    )
}

fn with_pane<'a>(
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

/// The arguments of the call with the number `n`.
fn args_of(f: &FakeRunner, n: usize) -> Vec<String> {
    f.calls.borrow()[n].1.clone()
}

#[test]
fn signal_and_clear_run_the_exact_commands_for_each_terminal() {
    for (terminal, program) in [(&TERMINALS[0], "agtermctl"), (&TERMINALS[1], "ngtermctl")] {
        for pane in [None, Some("pane7")] {
            let root = Root::new("statusargs");
            let f = FakeRunner::new(vec![
                ok(&tree_with_status(Some("completed"))),
                ok(""),
                ok(""),
            ]);
            let mut p = with_pane(&f, &root, terminal, pane);
            p.signal_waiting();
            p.clear_waiting();

            let calls = f.calls.borrow();
            assert_eq!(calls.len(), 3);
            assert!(calls.iter().all(|(prog, _)| prog == program));
            assert_eq!(calls[0].1, ["tree", "--json"]);
            let expected = |state: &str| -> Vec<String> {
                let mut v: Vec<String> = ["session", "status", state]
                    .iter()
                    .map(ToString::to_string)
                    .collect();
                if let Some(id) = pane {
                    v.extend(["--pane-id".to_string(), id.to_string()]);
                }
                v.extend(["--target".to_string(), "sess1".to_string()]);
                v
            };
            assert_eq!(calls[1].1, expected("blocked"));
            assert_eq!(calls[2].1, expected("completed"));
        }
    }
}

#[test]
fn an_earlier_status_comes_back() {
    for earlier in ["active", "completed", "blocked"] {
        let root = Root::new("statusearlier");
        let f = FakeRunner::new(vec![ok(&tree_with_status(Some(earlier))), ok(""), ok("")]);
        let mut p = presenter(&f, &root);
        p.signal_waiting();
        assert_eq!(args_of(&f, 1)[2], "blocked");
        p.clear_waiting();
        assert_eq!(args_of(&f, 2)[2], earlier);
    }
}

#[test]
fn a_missing_status_field_gives_idle() {
    let root = Root::new("statusidle");
    let f = FakeRunner::new(vec![ok(&tree_with_status(None)), ok(""), ok("")]);
    let mut p = presenter(&f, &root);
    p.signal_waiting();
    p.clear_waiting();
    assert_eq!(args_of(&f, 2)[2], "idle");
}

#[test]
fn a_session_in_another_window_gives_active() {
    let root = Root::new("statuswin");
    let f = FakeRunner::new(vec![ok(TREE_OTHER_WINDOW), ok(""), ok("")]);
    let mut p = presenter(&f, &root);
    p.signal_waiting();
    assert_eq!(args_of(&f, 1)[2], "blocked");
    p.clear_waiting();
    assert_eq!(args_of(&f, 2)[2], "active");
}

#[test]
fn an_unreadable_tree_still_sets_blocked_and_restores_active() {
    let unreadable = [
        ok("not json"),
        ok(r#"{"ok":true,"result":{"windows":[]}}"#),
        ok(r#"{"error":"boom","ok":false}"#),
        fail("boom"),
        Err(io::Error::from(io::ErrorKind::NotFound)),
    ];
    for tree in unreadable {
        let root = Root::new("statusbadtree");
        let f = FakeRunner::new(vec![tree, ok(""), ok("")]);
        let mut p = presenter(&f, &root);
        p.signal_waiting();
        p.clear_waiting();
        assert_eq!(f.calls.borrow().len(), 3);
        assert_eq!(args_of(&f, 1)[..3], ["session", "status", "blocked"]);
        assert_eq!(args_of(&f, 2)[..3], ["session", "status", "active"]);
    }
}

#[test]
fn failed_commands_and_a_missing_program_cause_no_panic() {
    let root = Root::new("statusfail");
    let f = FakeRunner::new(vec![
        ok(&tree_with_status(Some("active"))),
        fail("no such session"),
        Err(io::Error::from(io::ErrorKind::PermissionDenied)),
        ok(&tree_with_status(Some("active"))),
        Err(io::Error::from(io::ErrorKind::NotFound)),
        Err(io::Error::from(io::ErrorKind::NotFound)),
    ]);
    let mut p = presenter(&f, &root);
    for _ in 0..2 {
        p.signal_waiting();
        p.clear_waiting();
    }
    assert_eq!(f.calls.borrow().len(), 6);
}

#[test]
fn clear_without_signal_runs_nothing() {
    let root = Root::new("statusnone");
    let f = FakeRunner::new(vec![]);
    presenter(&f, &root).clear_waiting();
    assert!(f.calls.borrow().is_empty());
}

#[test]
fn a_second_clear_runs_nothing() {
    let root = Root::new("statustwice");
    let f = FakeRunner::new(vec![ok(&tree_with_status(None)), ok(""), ok("")]);
    let mut p = presenter(&f, &root);
    p.signal_waiting();
    p.clear_waiting();
    p.clear_waiting();
    assert_eq!(f.calls.borrow().len(), 3);
}

/// The replies of the runner for a flow that ends with a dismissal:
/// open, tree, status `blocked`, poll, status restore.
/// With `status_fails`, the tree command and both status commands fail.
fn dismissed_queue(status_fails: bool) -> Vec<io::Result<RunOutput>> {
    let status = || if status_fails { fail("boom") } else { ok("") };
    let tree = if status_fails {
        fail("boom")
    } else {
        ok(&tree_with_status(Some("active")))
    };
    vec![
        ok(open_reply("p1")),
        tree,
        status(),
        exit_with(outcome_reply("dismissed", None)),
        status(),
    ]
}

/// The outcome and the exit code of `ask` and of `review` over a real presenter.
fn flow_results(status_fails: bool) -> Vec<(crate::answer::Outcome, u8)> {
    use crate::flow::{ask, review};
    use std::time::Duration;

    let render = |_: Option<&str>| "<html>".to_string();
    let root = Root::new("flowask");
    let f = FakeRunner::new(dismissed_queue(status_fails));
    let asked = ask(&mut presenter(&f, &root), render, 1, Duration::ZERO).unwrap();
    assert_eq!(f.calls.borrow().len(), 5);

    let root = Root::new("flowreview");
    let f = FakeRunner::new(dismissed_queue(status_fails));
    let reviewed = review(&mut presenter(&f, &root), render, Duration::ZERO).unwrap();
    assert_eq!(f.calls.borrow().len(), 5);

    [asked, reviewed]
        .into_iter()
        .map(|o| {
            let code = o.exit_code();
            (o, code)
        })
        .collect()
}

#[test]
fn a_failed_status_command_changes_neither_the_result_nor_the_exit_code() {
    let working = flow_results(false);
    let failing = flow_results(true);
    assert_eq!(working, failing);
    assert_eq!(failing[0], (crate::answer::Outcome::Dismissed, 2));
    assert_eq!(failing[1], (crate::answer::Outcome::Dismissed, 2));
}

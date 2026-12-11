//! Unit tests of the terminal presenter.

use super::*;
use std::cell::RefCell;
use std::collections::HashMap;

mod status;

fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let m: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    move |k| m.get(k).cloned()
}

#[test]
fn table_values() {
    let a = &TERMINALS[0];
    assert_eq!(
        [a.name, a.command, a.enabled_var, a.session_var, a.pane_var],
        [
            "agterm",
            "agtermctl",
            "AGTERM_ENABLED",
            "AGTERM_SESSION_ID",
            "AGTERM_PANE_ID"
        ]
    );
    let n = &TERMINALS[1];
    assert_eq!(
        [n.name, n.command, n.enabled_var, n.session_var, n.pane_var],
        [
            "ngterm",
            "ngtermctl",
            "NGTERM_ENABLED",
            "NGTERM_SESSION_ID",
            "NGTERM_PANE_ID"
        ]
    );
}

#[test]
fn detects_agterm_only() {
    let (t, s) = detect(env(&[("AGTERM_ENABLED", "1"), ("AGTERM_SESSION_ID", "s1")])).unwrap();
    assert_eq!((t.name, s.as_str()), ("agterm", "s1"));
}

#[test]
fn detects_ngterm_only() {
    let (t, s) = detect(env(&[("NGTERM_ENABLED", "1"), ("NGTERM_SESSION_ID", "n1")])).unwrap();
    assert_eq!((t.name, s.as_str()), ("ngterm", "n1"));
}

#[test]
fn both_gives_agterm() {
    let (t, _) = detect(env(&[
        ("AGTERM_ENABLED", "1"),
        ("AGTERM_SESSION_ID", "s1"),
        ("NGTERM_ENABLED", "1"),
        ("NGTERM_SESSION_ID", "n1"),
    ]))
    .unwrap();
    assert_eq!(t.name, "agterm");
}

#[test]
fn enabled_not_one_gives_none() {
    for v in ["0", "", "true"] {
        assert!(detect(env(&[("AGTERM_ENABLED", v), ("AGTERM_SESSION_ID", "s1")])).is_none());
    }
    assert!(detect(env(&[("AGTERM_SESSION_ID", "s1")])).is_none());
}

#[test]
fn empty_or_missing_session_gives_none() {
    assert!(detect(env(&[("AGTERM_ENABLED", "1"), ("AGTERM_SESSION_ID", "")])).is_none());
    assert!(detect(env(&[("AGTERM_ENABLED", "1")])).is_none());
}

#[test]
fn agterm_without_session_falls_through_to_ngterm() {
    let (t, _) = detect(env(&[
        ("AGTERM_ENABLED", "1"),
        ("NGTERM_ENABLED", "1"),
        ("NGTERM_SESSION_ID", "n1"),
    ]))
    .unwrap();
    assert_eq!(t.name, "ngterm");
}

/// A runner that records the calls and returns queued results.
struct FakeRunner {
    calls: RefCell<Vec<(String, Vec<String>)>>,
    results: RefCell<Vec<io::Result<RunOutput>>>,
}

impl FakeRunner {
    fn new(results: Vec<io::Result<RunOutput>>) -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            results: RefCell::new(results.into_iter().rev().collect()),
        }
    }
}

impl Runner for &FakeRunner {
    fn run(&self, program: &str, args: &[String]) -> io::Result<RunOutput> {
        self.calls
            .borrow_mut()
            .push((program.to_string(), args.to_vec()));
        self.results.borrow_mut().pop().expect("no queued result")
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the fake runner queues `io::Result` values"
)]
fn ok(stdout: &str) -> io::Result<RunOutput> {
    Ok(RunOutput {
        success: true,
        stdout: stdout.into(),
        stderr: String::new(),
    })
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the fake runner queues `io::Result` values"
)]
fn fail(stderr: &str) -> io::Result<RunOutput> {
    Ok(RunOutput {
        success: false,
        stdout: String::new(),
        stderr: stderr.into(),
    })
}

/// A non-zero exit with a JSON reply on stdout, as `--json` prints it.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the fake runner queues `io::Result` values"
)]
fn exit_with(stdout: &str) -> io::Result<RunOutput> {
    Ok(RunOutput {
        success: false,
        stdout: stdout.into(),
        stderr: String::new(),
    })
}

/// The raw reply of `overlay open --json`.
fn open_reply(id: &str) -> &'static str {
    Box::leak(format!(r#"{{"ok":true,"result":{{"pageID":"{id}"}}}}"#).into_boxed_str())
}

/// The raw reply of `overlay result --page ID --json`.
fn outcome_reply(outcome: &str, value: Option<&str>) -> &'static str {
    let v = value.map_or(String::new(), |v| {
        format!(r#","value":{}"#, serde_json::to_string(v).unwrap())
    });
    Box::leak(
        format!(
            r#"{{"ok":true,"result":{{"pageOutcome":{{"pageID":"p1","outcome":"{outcome}"{v}}}}}}}"#
        )
        .into_boxed_str(),
    )
}

/// A fresh temp root that is removed at the end of the test.
struct Root(PathBuf);

impl Root {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!(
            "nitpickrs-test-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&p).unwrap();
        Root(p)
    }

    fn entries(&self) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn presenter<'a>(f: &'a FakeRunner, root: &Root) -> TerminalPresenter<&'a FakeRunner> {
    TerminalPresenter::with_runner(&TERMINALS[0], "sess1".into(), None, f, root.0.clone())
}

#[test]
fn open_runs_command_writes_files_and_returns_id() {
    let root = Root::new("open");
    let f = FakeRunner::new(vec![ok(open_reply("p42"))]);
    let id = presenter(&f, &root).open("<html>x</html>").unwrap();
    assert_eq!(id, "p42");

    let calls = f.calls.borrow();
    let (prog, args) = &calls[0];
    assert_eq!(prog, "agtermctl");
    let dirs = root.entries();
    assert_eq!(dirs.len(), 1);
    assert!(dirs[0].starts_with("nitpickrs-"));
    let dir = root.0.join(&dirs[0]);
    let file = dir.join("page.html");
    assert_eq!(
        args,
        &[
            "session".to_string(),
            "overlay".into(),
            "open".into(),
            "--html".into(),
            file.to_string_lossy().into_owned(),
            "--js".into(),
            "--size-percent".into(),
            "60".into(),
            "--width".into(),
            "768".into(),
            "--json".into(),
            "--target".into(),
            "sess1".into(),
        ]
    );
    assert_eq!(fs::read_to_string(file).unwrap(), "<html>x</html>");
    assert_eq!(fs::read_to_string(dir.join("page-id")).unwrap(), "p42");
}

#[test]
fn slot_taken_is_unavailable_and_removes_dir() {
    for msg in ["error: overlay already open", "overlay hidden\n"] {
        let root = Root::new("slot");
        let f = FakeRunner::new(vec![fail(msg)]);
        let e = presenter(&f, &root).open("x").unwrap_err();
        assert!(matches!(e, PresentError::Unavailable(_)), "{e:?}");
        assert!(e.to_string().contains("overlay slot"));
        assert_eq!(root.entries(), [] as [String; 0]);
    }
}

#[test]
fn other_open_failure_is_failed_with_stderr() {
    let root = Root::new("fail");
    let f = FakeRunner::new(vec![fail("boom")]);
    let e = presenter(&f, &root).open("x").unwrap_err();
    assert!(matches!(&e, PresentError::Failed(m) if m.contains("boom")));
    assert_eq!(root.entries(), [] as [String; 0]);
}

#[test]
fn slot_taken_in_json_error_is_unavailable() {
    let root = Root::new("slotjson");
    let f = FakeRunner::new(vec![exit_with(
        r#"{"error":"overlay already open","ok":false}"#,
    )]);
    let e = presenter(&f, &root).open("x").unwrap_err();
    assert!(matches!(e, PresentError::Unavailable(_)), "{e:?}");
    assert_eq!(e.exit_code(), 3);
    assert_eq!(root.entries(), [] as [String; 0]);
}

#[test]
fn json_error_on_exit_zero_is_failed() {
    let root = Root::new("okfalse");
    let f = FakeRunner::new(vec![ok(r#"{"error":"no such session","ok":false}"#)]);
    let e = presenter(&f, &root).open("x").unwrap_err();
    assert!(matches!(&e, PresentError::Failed(m) if m.contains("no such session")));
    assert_eq!(root.entries(), [] as [String; 0]);
}

#[test]
fn flat_open_output_is_failed() {
    let root = Root::new("flat");
    let f = FakeRunner::new(vec![ok(r#"{"pageID":"p1"}"#)]);
    let e = presenter(&f, &root).open("x").unwrap_err();
    assert!(matches!(e, PresentError::Failed(_)));
    assert_eq!(root.entries(), [] as [String; 0]);
}

#[test]
fn bad_open_output_is_failed_and_removes_dir() {
    let root = Root::new("badout");
    let f = FakeRunner::new(vec![ok("not json")]);
    let e = presenter(&f, &root).open("x").unwrap_err();
    assert!(matches!(e, PresentError::Failed(_)));
    assert_eq!(root.entries(), [] as [String; 0]);
}

#[test]
fn missing_command_is_unavailable() {
    let root = Root::new("missing");
    let f = FakeRunner::new(vec![Err(io::Error::from(io::ErrorKind::NotFound))]);
    let e = presenter(&f, &root).open("x").unwrap_err();
    assert!(matches!(&e, PresentError::Unavailable(m) if m.contains("agtermctl")));
    assert_eq!(root.entries(), [] as [String; 0]);
}

#[test]
fn poll_args_and_states() {
    let root = Root::new("poll");
    let f = FakeRunner::new(vec![
        // exit 0: submitted
        ok(outcome_reply("submitted", Some(r#"{"q1":["a"]}"#))),
        // exit 2: dismissed
        exit_with(outcome_reply("dismissed", None)),
        // exit 1: still pending
        exit_with(outcome_reply("pending", None)),
        // exit 1: error as JSON on stdout
        exit_with(r#"{"error":"no such page","ok":false}"#),
        // exit 1: error as text on stderr only
        fail("no such page"),
        // an outcome that nobody knows
        ok(outcome_reply("weird", None)),
        // the flat shape is not the real one
        ok(r#"{"pageID":"p1","outcome":"submitted","value":"x"}"#),
    ]);
    let mut p = presenter(&f, &root);
    assert_eq!(
        p.poll("p1").unwrap(),
        PageState::Submitted(r#"{"q1":["a"]}"#.into())
    );
    assert_eq!(
        f.calls.borrow()[0].1,
        [
            "session", "overlay", "result", "--page", "p1", "--json", "--target", "sess1"
        ]
    );
    assert_eq!(p.poll("p1").unwrap(), PageState::Dismissed);
    assert_eq!(p.poll("p1").unwrap(), PageState::Open);
    for _ in 0..2 {
        assert!(matches!(p.poll("p1"), Err(PresentError::Failed(m)) if m.contains("no such page")));
    }
    assert!(matches!(p.poll("p1"), Err(PresentError::Failed(m)) if m.contains("weird")));
    assert!(matches!(p.poll("p1"), Err(PresentError::Failed(_))));
}

#[test]
fn close_removes_only_the_matching_dir() {
    let root = Root::new("close");
    let f = FakeRunner::new(vec![ok(open_reply("p1")), ok(open_reply("p2"))]);
    let mut p = presenter(&f, &root);
    p.open("a").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2));
    p.open("b").unwrap();
    let other = root.0.join("other-dir");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("page-id"), "p1").unwrap();
    assert_eq!(root.entries().len(), 3);

    p.close("p1");
    let left = root.entries();
    assert_eq!(left.len(), 2);
    assert!(left.contains(&"other-dir".to_string()));
    let kept = left.iter().find(|n| n.starts_with("nitpickrs-")).unwrap();
    assert_eq!(
        fs::read_to_string(root.0.join(kept).join("page-id")).unwrap(),
        "p2"
    );
    p.close("unknown");
    assert_eq!(root.entries().len(), 2);
}

/// The raw reply of `tree --json` with one overlay page in the session `sess1`.
/// Another session sits next to it, as in the real reply.
fn tree_reply(page: Option<&str>) -> String {
    let overlays = page.map_or(String::new(), |id| {
        format!(r#"{{"id":"{id}","kind":"html"}}"#)
    });
    format!(
        r#"{{"ok":true,"result":{{"tree":{{"workspaces":[{{"id":"ws1","name":"main","sessions":[{{"id":"other","title":"zsh","htmlOverlays":[]}},{{"id":"sess1","title":"zsh","htmlOverlays":[{overlays}]}}]}}]}}}}}}"#
    )
}

/// The raw reply of `tree --json` for the frontmost window, which holds only other sessions.
const TREE_OTHER_WINDOW: &str = r#"{"ok":true,"result":{"tree":{"workspaces":[{"id":"ws9","name":"main","sessions":[{"id":"elsewhere","title":"zsh","htmlOverlays":[{"id":"p2"}]}]}]}}}"#;

#[test]
fn close_overlay_runs_the_close_command_for_each_terminal() {
    for (terminal, program) in [(&TERMINALS[0], "agtermctl"), (&TERMINALS[1], "ngtermctl")] {
        let root = Root::new("closeov");
        let f = FakeRunner::new(vec![ok(&tree_reply(Some("p1"))), ok("")]);
        let mut p =
            TerminalPresenter::with_runner(terminal, "sess1".into(), None, &f, root.0.clone());
        p.close_overlay("p1");
        let calls = f.calls.borrow();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, program);
        assert_eq!(calls[0].1, ["tree", "--json"]);
        assert_eq!(calls[1].0, program);
        assert_eq!(
            calls[1].1,
            ["session", "overlay", "close", "--target", "sess1"]
        );
    }
}

#[test]
fn close_overlay_leaves_a_different_page_alone() {
    let root = Root::new("closeother");
    let f = FakeRunner::new(vec![ok(&tree_reply(Some("p2")))]);
    presenter(&f, &root).close_overlay("p1");
    assert_eq!(f.calls.borrow().len(), 1);
}

#[test]
fn close_overlay_closes_when_the_session_is_in_another_window() {
    let root = Root::new("closewin");
    let f = FakeRunner::new(vec![ok(TREE_OTHER_WINDOW), ok("")]);
    presenter(&f, &root).close_overlay("p1");
    let calls = f.calls.borrow();
    assert_eq!(calls.len(), 2);
    assert_eq!(
        calls[1].1,
        ["session", "overlay", "close", "--target", "sess1"]
    );
}

#[test]
fn close_overlay_leaves_an_empty_slot_alone() {
    let root = Root::new("closeempty");
    let f = FakeRunner::new(vec![ok(&tree_reply(None))]);
    presenter(&f, &root).close_overlay("p1");
    assert_eq!(f.calls.borrow().len(), 1);
}

#[test]
fn close_overlay_does_not_close_when_the_tree_is_unreadable() {
    let root = Root::new("closebad");
    let f = FakeRunner::new(vec![
        ok("not json"),
        ok(r#"{"ok":true,"result":{"windows":[]}}"#),
        fail("boom"),
        Err(io::Error::from(io::ErrorKind::NotFound)),
    ]);
    let mut p = presenter(&f, &root);
    for _ in 0..4 {
        p.close_overlay("p1");
    }
    assert_eq!(f.calls.borrow().len(), 4);
}

#[test]
fn close_overlay_ignores_a_failed_close() {
    let root = Root::new("closefail");
    let f = FakeRunner::new(vec![
        ok(&tree_reply(Some("p1"))),
        fail("no overlay"),
        ok(&tree_reply(Some("p1"))),
        Err(io::Error::from(io::ErrorKind::PermissionDenied)),
    ]);
    let mut p = presenter(&f, &root);
    for _ in 0..2 {
        p.close_overlay("p1");
    }
    assert_eq!(f.calls.borrow().len(), 4);
}

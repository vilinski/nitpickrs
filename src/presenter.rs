//! The terminal presenter: shows a page in an agterm or ngterm overlay and reads the result.
//!
//! Both terminals have the same overlay subcommands, so one name table covers both.
//! The presenter does not use `--block`: it opens the page and the caller polls the result.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;

/// The names that differ between agterm and ngterm.
#[derive(Debug, PartialEq, Eq)]
pub struct Terminal {
    /// The name of the terminal for messages.
    pub name: &'static str,
    /// The control program on `PATH`.
    pub command: &'static str,
    /// The variable that is `1` inside a session of the terminal.
    pub enabled_var: &'static str,
    /// The variable with the id of the current session.
    pub session_var: &'static str,
}

/// The known terminals, in the order of detection.
pub const TERMINALS: [Terminal; 2] = [
    Terminal {
        name: "agterm",
        command: "agtermctl",
        enabled_var: "AGTERM_ENABLED",
        session_var: "AGTERM_SESSION_ID",
    },
    Terminal {
        name: "ngterm",
        command: "ngtermctl",
        enabled_var: "NGTERM_ENABLED",
        session_var: "NGTERM_SESSION_ID",
    },
];

/// Finds the first terminal that is enabled and has a session id.
///
/// `lookup` reads one variable; `main` passes the process environment.
pub fn detect(lookup: impl Fn(&str) -> Option<String>) -> Option<(&'static Terminal, String)> {
    TERMINALS.iter().find_map(|t| {
        if lookup(t.enabled_var).as_deref() != Some("1") {
            return None;
        }
        lookup(t.session_var)
            .filter(|s| !s.is_empty())
            .map(|s| (t, s))
    })
}

/// The state of a page in the overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageState {
    /// The page waits for the human.
    Open,
    /// The page submitted this value.
    Submitted(String),
    /// The human closed the page without an answer.
    Dismissed,
}

/// Why a page could not be shown or read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PresentError {
    /// No terminal, no command or the overlay slot is taken (exit 3).
    #[error("{0}")]
    Unavailable(String),
    /// Any other failure (exit 1).
    #[error("{0}")]
    Failed(String),
}

impl PresentError {
    /// Process exit code: 3 for unavailable, 1 for failed.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::Unavailable(_) => 3,
            Self::Failed(_) => 1,
        }
    }
}

/// Shows a page and reads its state.
pub trait Presenter {
    /// Opens the page and returns the page id.
    ///
    /// # Errors
    ///
    /// Returns [`PresentError::Unavailable`] when no overlay can be shown now,
    /// and [`PresentError::Failed`] for any other failure.
    fn open(&mut self, html: &str) -> Result<String, PresentError>;
    /// Reads the state of the page.
    ///
    /// # Errors
    ///
    /// Returns [`PresentError`] when the terminal cannot report the state of the page.
    fn poll(&mut self, page: &str) -> Result<PageState, PresentError>;
    /// Removes the temp files of the page. Best effort, never fails.
    fn close(&mut self, page: &str);
}

/// The output of one finished command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutput {
    /// True when the exit code is 0.
    pub success: bool,
    /// The standard output as text.
    pub stdout: String,
    /// The standard error as text.
    pub stderr: String,
}

/// Runs an external program.
pub trait Runner {
    /// Runs `program` with `args` and waits for its end.
    ///
    /// # Errors
    ///
    /// Returns the I/O error when the program cannot be started.
    fn run(&self, program: &str, args: &[String]) -> io::Result<RunOutput>;
}

/// Runs programs with `std::process::Command`.
pub struct SystemRunner;

impl Runner for SystemRunner {
    fn run(&self, program: &str, args: &[String]) -> io::Result<RunOutput> {
        let out = Command::new(program).args(args).output()?;
        Ok(RunOutput {
            success: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

const DIR_PREFIX: &str = "nitpickrs-";
const PAGE_FILE: &str = "page.html";
const ID_FILE: &str = "page-id";
/// Size of the floating panel as a percentage of the pane.
const PANEL_SIZE_PERCENT: &str = "60";
/// 768 = the `main` max-width 720 in assets/page.css plus the body padding 2 x 24.
const PANEL_WIDTH: &str = "768";

/// A presenter that calls `agtermctl` or `ngtermctl`.
pub struct TerminalPresenter<R: Runner> {
    terminal: &'static Terminal,
    session: String,
    runner: R,
    temp_root: PathBuf,
}

impl TerminalPresenter<SystemRunner> {
    /// A presenter for `session` that runs the real control program
    /// and keeps its pages in the temp directory of the system.
    #[must_use]
    pub fn new(terminal: &'static Terminal, session: String) -> Self {
        Self::with_runner(terminal, session, SystemRunner, std::env::temp_dir())
    }
}

/// The raw reply of `agtermctl ... --json`: `{"ok":true,"result":{...}}` on success and
/// `{"ok":false,"error":"..."}` on failure.
#[derive(Deserialize)]
struct Reply<T> {
    ok: Option<bool>,
    result: Option<T>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct OpenResult {
    #[serde(rename = "pageID")]
    page_id: String,
}

#[derive(Deserialize)]
struct PollResult {
    #[serde(rename = "pageOutcome")]
    page_outcome: PageOutcome,
}

#[derive(Deserialize)]
struct PageOutcome {
    outcome: Option<String>,
    value: Option<String>,
}

/// The text of a failed command: the `error` field of the JSON reply, else stderr, else stdout.
fn failure_text<T>(reply: Option<&Reply<T>>, out: &RunOutput) -> String {
    reply
        .and_then(|r| r.error.as_deref())
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(str::to_string)
        .or_else(|| Some(out.stderr.trim().to_string()).filter(|e| !e.is_empty()))
        .unwrap_or_else(|| out.stdout.trim().to_string())
}

impl<R: Runner> TerminalPresenter<R> {
    /// A presenter with its own runner and temp directory, for tests.
    pub const fn with_runner(
        terminal: &'static Terminal,
        session: String,
        runner: R,
        temp_root: PathBuf,
    ) -> Self {
        Self {
            terminal,
            session,
            runner,
            temp_root,
        }
    }

    fn run(&self, args: &[String]) -> Result<RunOutput, PresentError> {
        self.runner.run(self.terminal.command, args).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                PresentError::Unavailable(format!("command `{}` not found", self.terminal.command))
            } else {
                PresentError::Failed(format!("cannot run `{}`: {e}", self.terminal.command))
            }
        })
    }

    /// Runs `overlay open` and reads the page id from its output.
    fn open_overlay(&self, file: &Path) -> Result<String, PresentError> {
        let args = vec![
            "session".to_string(),
            "overlay".into(),
            "open".into(),
            "--html".into(),
            file.to_string_lossy().into_owned(),
            "--js".into(),
            "--size-percent".into(),
            PANEL_SIZE_PERCENT.into(),
            "--width".into(),
            PANEL_WIDTH.into(),
            "--json".into(),
            "--target".into(),
            self.session.clone(),
        ];
        let out = self.run(&args)?;
        // With `--json` an error is printed as JSON on stdout, so read stdout whatever
        // the exit code is.
        let reply = serde_json::from_str::<Reply<OpenResult>>(out.stdout.trim());
        if out.success {
            return match reply {
                Ok(Reply {
                    ok: Some(true) | None,
                    result: Some(r),
                    ..
                }) => Ok(r.page_id),
                Ok(_) => Err(PresentError::Failed(format!(
                    "overlay open failed: {}",
                    failure_text(reply.as_ref().ok(), &out)
                ))),
                Err(e) => Err(PresentError::Failed(format!(
                    "unexpected overlay open output: {e}"
                ))),
            };
        }
        let err = failure_text(reply.as_ref().ok(), &out);
        let slot_taken = [err.as_str(), out.stderr.as_str(), out.stdout.as_str()]
            .iter()
            .any(|t| t.contains("overlay already open") || t.contains("overlay hidden"));
        Err(if slot_taken {
            PresentError::Unavailable(format!(
                "the overlay slot of the {} session is taken ({err}); \
                 close the open overlay and try again",
                self.terminal.name
            ))
        } else {
            PresentError::Failed(format!("overlay open failed: {err}"))
        })
    }
}

impl<R: Runner> Presenter for TerminalPresenter<R> {
    fn open(&mut self, html: &str) -> Result<String, PresentError> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = self
            .temp_root
            .join(format!("{DIR_PREFIX}{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir)
            .map_err(|e| PresentError::Failed(format!("cannot create {}: {e}", dir.display())))?;
        let file = dir.join(PAGE_FILE);
        if let Err(e) = fs::write(&file, html) {
            let _ = fs::remove_dir_all(&dir);
            return Err(PresentError::Failed(format!(
                "cannot write {}: {e}",
                file.display()
            )));
        }

        match self.open_overlay(&file) {
            Ok(id) => {
                if let Err(e) = fs::write(dir.join(ID_FILE), &id) {
                    let _ = fs::remove_dir_all(&dir);
                    return Err(PresentError::Failed(format!("cannot write page id: {e}")));
                }
                Ok(id)
            }
            Err(e) => {
                let _ = fs::remove_dir_all(&dir);
                Err(e)
            }
        }
    }

    fn poll(&mut self, page: &str) -> Result<PageState, PresentError> {
        // `result --page` exits 0 when submitted, 2 when dismissed and 1 while the page is
        // pending or on error. `--json` prints the raw reply in every case, so the JSON
        // decides and the exit code does not.
        let args = vec![
            "session".to_string(),
            "overlay".into(),
            "result".into(),
            "--page".into(),
            page.to_string(),
            "--json".into(),
            "--target".into(),
            self.session.clone(),
        ];
        let out = self.run(&args)?;
        let reply = serde_json::from_str::<Reply<PollResult>>(out.stdout.trim());
        let outcome = match &reply {
            Ok(r) if r.ok != Some(false) => r.result.as_ref().map(|r| &r.page_outcome),
            _ => None,
        };
        let Some(o) = outcome else {
            return Err(PresentError::Failed(format!(
                "overlay result failed: {}",
                failure_text(reply.as_ref().ok(), &out)
            )));
        };
        match o.outcome.as_deref() {
            Some("submitted") => Ok(PageState::Submitted(o.value.clone().unwrap_or_default())),
            Some("dismissed") => Ok(PageState::Dismissed),
            Some("pending") => Ok(PageState::Open),
            other => Err(PresentError::Failed(format!(
                "unexpected overlay result outcome: {}",
                other.unwrap_or("none")
            ))),
        }
    }

    fn close(&mut self, page: &str) {
        let Ok(entries) = fs::read_dir(&self.temp_root) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let named = entry
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with(DIR_PREFIX));
            if named
                && path.is_dir()
                && fs::read_to_string(path.join(ID_FILE)).is_ok_and(|s| s == page)
            {
                let _ = fs::remove_dir_all(&path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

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
            [a.name, a.command, a.enabled_var, a.session_var],
            ["agterm", "agtermctl", "AGTERM_ENABLED", "AGTERM_SESSION_ID"]
        );
        let n = &TERMINALS[1];
        assert_eq!(
            [n.name, n.command, n.enabled_var, n.session_var],
            ["ngterm", "ngtermctl", "NGTERM_ENABLED", "NGTERM_SESSION_ID"]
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
        TerminalPresenter::with_runner(&TERMINALS[0], "sess1".into(), f, root.0.clone())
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
            assert!(
                matches!(p.poll("p1"), Err(PresentError::Failed(m)) if m.contains("no such page"))
            );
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
}

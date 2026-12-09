//! The terminal presenter: shows a page in an agterm or ngterm overlay and reads the result.
//!
//! Both terminals have the same overlay subcommands, so one name table covers both.
//! The presenter does not use `--block`: it opens the page and the caller polls the result.

use std::fmt;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;

/// The names that differ between agterm and ngterm.
#[derive(Debug, PartialEq, Eq)]
pub struct Terminal {
    pub name: &'static str,
    pub command: &'static str,
    pub enabled_var: &'static str,
    pub session_var: &'static str,
    pub page_object: &'static str,
    pub html_attr: &'static str,
}

/// The known terminals, in the order of detection.
pub const TERMINALS: [Terminal; 2] = [
    Terminal {
        name: "agterm",
        command: "agtermctl",
        enabled_var: "AGTERM_ENABLED",
        session_var: "AGTERM_SESSION_ID",
        page_object: "window.agterm",
        html_attr: "data-agterm",
    },
    Terminal {
        name: "ngterm",
        command: "ngtermctl",
        enabled_var: "NGTERM_ENABLED",
        session_var: "NGTERM_SESSION_ID",
        page_object: "window.ngterm",
        html_attr: "data-ngterm",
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
    Open,
    Submitted(String),
    Dismissed,
}

/// Why a page could not be shown or read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresentError {
    /// No terminal, no command or the overlay slot is taken (exit 3).
    Unavailable(String),
    /// Any other failure (exit 1).
    Failed(String),
}

impl PresentError {
    /// Process exit code: 3 for unavailable, 1 for failed.
    pub fn exit_code(&self) -> i32 {
        match self {
            PresentError::Unavailable(_) => 3,
            PresentError::Failed(_) => 1,
        }
    }
}

impl fmt::Display for PresentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PresentError::Unavailable(m) | PresentError::Failed(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for PresentError {}

/// Shows a page and reads its state.
pub trait Presenter {
    /// Opens the page and returns the page id.
    fn open(&mut self, html: &str) -> Result<String, PresentError>;
    /// Reads the state of the page.
    fn poll(&mut self, page: &str) -> Result<PageState, PresentError>;
    /// Removes the temp files of the page. Best effort, never fails.
    fn close(&mut self, page: &str);
}

/// The output of one finished command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Runs an external program.
pub trait Runner {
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

/// A presenter that calls `agtermctl` or `ngtermctl`.
pub struct TerminalPresenter<R: Runner> {
    terminal: &'static Terminal,
    session: String,
    runner: R,
    temp_root: PathBuf,
}

impl TerminalPresenter<SystemRunner> {
    pub fn new(terminal: &'static Terminal, session: String) -> Self {
        Self::with_runner(terminal, session, SystemRunner, std::env::temp_dir())
    }
}

#[derive(Deserialize)]
struct OpenOut {
    #[serde(rename = "pageID")]
    page_id: String,
}

#[derive(Deserialize)]
struct ResultOut {
    outcome: Option<String>,
    value: Option<String>,
}

impl<R: Runner> TerminalPresenter<R> {
    pub fn with_runner(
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

    fn run(&self, args: Vec<String>) -> Result<RunOutput, PresentError> {
        self.runner.run(self.terminal.command, &args).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                PresentError::Unavailable(format!("command `{}` not found", self.terminal.command))
            } else {
                PresentError::Failed(format!("cannot run `{}`: {e}", self.terminal.command))
            }
        })
    }

    /// Runs `overlay open` and reads the page id from its output.
    fn open_overlay(&self, file: &std::path::Path) -> Result<String, PresentError> {
        // `agtermctl session overlay open --help` could not be read in this session
        // (the permission system refused the call), so these arguments follow the plan:
        // `--html FILE --js --json --target SESSION`, and `--json` prints `{"pageID": ...}`.
        // The owner checks the real round trip by hand.
        let args = vec![
            "session".to_string(),
            "overlay".into(),
            "open".into(),
            "--html".into(),
            file.to_string_lossy().into_owned(),
            "--js".into(),
            "--json".into(),
            "--target".into(),
            self.session.clone(),
        ];
        let out = self.run(args)?;
        if !out.success {
            let err = out.stderr.trim();
            return Err(
                if err.contains("overlay already open") || err.contains("overlay hidden") {
                    PresentError::Unavailable(format!(
                        "the overlay slot of the {} session is taken ({err}); \
                         close the open overlay and try again",
                        self.terminal.name
                    ))
                } else {
                    PresentError::Failed(format!("overlay open failed: {err}"))
                },
            );
        }
        serde_json::from_str::<OpenOut>(out.stdout.trim())
            .map(|o| o.page_id)
            .map_err(|e| PresentError::Failed(format!("unexpected overlay open output: {e}")))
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
        // `agtermctl session overlay result --help` could not be read in this session
        // either, so this follows the plan: `--page ID --json --target SESSION` prints
        // `{pageID, outcome, value}`; `outcome` is `submitted` or `dismissed`, and any
        // other or missing `outcome` means the page is still open.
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
        let out = self.run(args)?;
        if !out.success {
            return Err(PresentError::Failed(format!(
                "overlay result failed: {}",
                out.stderr.trim()
            )));
        }
        let r: ResultOut = serde_json::from_str(out.stdout.trim())
            .map_err(|e| PresentError::Failed(format!("unexpected overlay result output: {e}")))?;
        Ok(match r.outcome.as_deref() {
            Some("submitted") => PageState::Submitted(r.value.unwrap_or_default()),
            Some("dismissed") => PageState::Dismissed,
            _ => PageState::Open,
        })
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
            [
                a.name,
                a.command,
                a.enabled_var,
                a.session_var,
                a.page_object,
                a.html_attr
            ],
            [
                "agterm",
                "agtermctl",
                "AGTERM_ENABLED",
                "AGTERM_SESSION_ID",
                "window.agterm",
                "data-agterm"
            ]
        );
        let n = &TERMINALS[1];
        assert_eq!(
            [
                n.name,
                n.command,
                n.enabled_var,
                n.session_var,
                n.page_object,
                n.html_attr
            ],
            [
                "ngterm",
                "ngtermctl",
                "NGTERM_ENABLED",
                "NGTERM_SESSION_ID",
                "window.ngterm",
                "data-ngterm"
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

    fn ok(stdout: &str) -> io::Result<RunOutput> {
        Ok(RunOutput {
            success: true,
            stdout: stdout.into(),
            stderr: String::new(),
        })
    }

    fn fail(stderr: &str) -> io::Result<RunOutput> {
        Ok(RunOutput {
            success: false,
            stdout: String::new(),
            stderr: stderr.into(),
        })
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
        let f = FakeRunner::new(vec![ok(r#"{"pageID":"p42"}"#)]);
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
            assert!(root.entries().is_empty());
        }
    }

    #[test]
    fn other_open_failure_is_failed_with_stderr() {
        let root = Root::new("fail");
        let f = FakeRunner::new(vec![fail("boom")]);
        let e = presenter(&f, &root).open("x").unwrap_err();
        assert!(matches!(&e, PresentError::Failed(m) if m.contains("boom")));
        assert!(root.entries().is_empty());
    }

    #[test]
    fn bad_open_output_is_failed_and_removes_dir() {
        let root = Root::new("badout");
        let f = FakeRunner::new(vec![ok("not json")]);
        let e = presenter(&f, &root).open("x").unwrap_err();
        assert!(matches!(e, PresentError::Failed(_)));
        assert!(root.entries().is_empty());
    }

    #[test]
    fn missing_command_is_unavailable() {
        let root = Root::new("missing");
        let f = FakeRunner::new(vec![Err(io::Error::from(io::ErrorKind::NotFound))]);
        let e = presenter(&f, &root).open("x").unwrap_err();
        assert!(matches!(&e, PresentError::Unavailable(m) if m.contains("agtermctl")));
        assert!(root.entries().is_empty());
    }

    #[test]
    fn poll_args_and_states() {
        let root = Root::new("poll");
        let f = FakeRunner::new(vec![
            ok(r#"{"pageID":"p1"}"#),
            ok(r#"{"pageID":"p1","outcome":"submitted","value":"{\"q1\":[\"a\"]}"}"#),
            ok(r#"{"pageID":"p1","outcome":"dismissed"}"#),
            ok(r#"{"pageID":"p1"}"#),
            ok(r#"{"pageID":"p1","outcome":"pending"}"#),
            fail("no such page"),
        ]);
        let mut p = presenter(&f, &root);
        p.poll("p1").unwrap();
        assert_eq!(
            f.calls.borrow()[0].1,
            [
                "session", "overlay", "result", "--page", "p1", "--json", "--target", "sess1"
            ]
        );
        assert_eq!(
            p.poll("p1").unwrap(),
            PageState::Submitted(r#"{"q1":["a"]}"#.into())
        );
        assert_eq!(p.poll("p1").unwrap(), PageState::Dismissed);
        assert_eq!(p.poll("p1").unwrap(), PageState::Open);
        assert_eq!(p.poll("p1").unwrap(), PageState::Open);
        assert!(matches!(p.poll("p1"), Err(PresentError::Failed(m)) if m.contains("no such page")));
    }

    #[test]
    fn close_removes_only_the_matching_dir() {
        let root = Root::new("close");
        let f = FakeRunner::new(vec![ok(r#"{"pageID":"p1"}"#), ok(r#"{"pageID":"p2"}"#)]);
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

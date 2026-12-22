//! The presenters: they show a page and read its result.
//!
//! [`TerminalPresenter`] uses an agterm or ngterm overlay. [`HttpPresenter`] serves the page on
//! localhost for a caller without a terminal session.
//!
//! Both terminals have the same overlay subcommands, so one name table covers both.
//! The terminal presenter does not use `--block`: it opens the page and the caller polls the result.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;

mod dialog;
mod http;
mod tree;

pub use dialog::ASK_AGAIN_SECS;
pub use http::HttpPresenter;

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
    /// The variable with the id of the current pane, when the terminal is known to set one.
    /// `None` for ngterm: its pane variable and its status command are not checked.
    pub pane_var: Option<&'static str>,
}

/// The known terminals, in the order of detection.
pub const TERMINALS: [Terminal; 2] = [
    Terminal {
        name: "agterm",
        command: "agtermctl",
        enabled_var: "AGTERM_ENABLED",
        session_var: "AGTERM_SESSION_ID",
        pane_var: Some("AGTERM_PANE_ID"),
    },
    Terminal {
        name: "ngterm",
        command: "ngtermctl",
        enabled_var: "NGTERM_ENABLED",
        session_var: "NGTERM_SESSION_ID",
        pane_var: None,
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
    /// The page cannot be shown now (exit 3): no terminal, no command, the overlay slot is
    /// taken, or the page server cannot start.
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
///
/// A presenter without a terminal session has no overlay, no status and no dialog.
/// Its methods for these parts do nothing, and [`Presenter::ask_again`] returns false.
pub trait Presenter {
    /// Opens the page and returns the page id.
    ///
    /// # Errors
    ///
    /// Returns [`PresentError::Unavailable`] when the page cannot be shown now,
    /// and [`PresentError::Failed`] for any other failure.
    fn open(&mut self, html: &str) -> Result<String, PresentError>;
    /// Reads the state of the page.
    ///
    /// # Errors
    ///
    /// Returns [`PresentError`] when the state of the page cannot be read.
    fn poll(&mut self, page: &str) -> Result<PageState, PresentError>;
    /// Closes the overlay panel of a page. Best effort, never fails.
    /// Does nothing when the presenter has no overlay.
    ///
    /// `ask` calls it after the submitted value was read and at the timeout.
    /// It closes the panel only when the overlay in the slot is still
    /// this page, so it never closes a newer page.
    /// It does not touch the temp files.
    fn close_overlay(&mut self, page: &str);
    /// Removes the temp files of the page, if it has any. Best effort, never fails.
    fn close(&mut self, page: &str);
    /// Shows that the agent waits for the human: remembers the status of the session
    /// and sets the status `blocked`. Best effort, never fails.
    /// Does nothing when the presenter has no session.
    ///
    /// Call it after the page opened, and call [`Presenter::clear_waiting`] when it is done.
    fn signal_waiting(&mut self);
    /// Sets the status that [`Presenter::signal_waiting`] remembered.
    /// Best effort, never fails. Does nothing when nothing was remembered.
    fn clear_waiting(&mut self);
    /// Asks the human in a dialog whether the page opens again with the started text.
    /// The dialog closes itself after [`ASK_AGAIN_SECS`]. True only for Yes; never fails.
    /// Always false when the presenter has no dialog.
    fn ask_again(&mut self) -> bool;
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
    pane: Option<String>,
    runner: R,
    temp_root: PathBuf,
    /// The status that `clear_waiting` sets, remembered by `signal_waiting`.
    restore_status: Option<String>,
}

impl TerminalPresenter<SystemRunner> {
    /// A presenter for `session` that runs the real control program
    /// and keeps its pages in the temp directory of the system.
    ///
    /// `pane` is the id of the pane of the agent, when the terminal sets one.
    #[must_use]
    pub fn new(terminal: &'static Terminal, session: String, pane: Option<String>) -> Self {
        Self::with_runner(terminal, session, pane, SystemRunner, std::env::temp_dir())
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
        pane: Option<String>,
        runner: R,
        temp_root: PathBuf,
    ) -> Self {
        Self {
            terminal,
            session,
            pane,
            runner,
            temp_root,
            restore_status: None,
        }
    }

    /// Runs `session status STATE` for the session and, when set, the pane.
    /// Ignores every error: the status is only a signal for the human.
    fn set_status(&self, state: &str) {
        let mut args = vec!["session".to_string(), "status".into(), state.into()];
        if let Some(pane) = &self.pane {
            args.push("--pane-id".into());
            args.push(pane.clone());
        }
        args.push("--target".into());
        args.push(self.session.clone());
        let _ = self.run(&args);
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
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder
            .create(&dir)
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

    fn close_overlay(&mut self, page: &str) {
        // UNVERIFIED: the form `tree --json` with `result.tree.workspaces[].sessions[].
        // htmlOverlays[].id` is taken from the agterm reference, and the form `session overlay
        // close --target SESSION` is assumed. `close` has no page id, so it closes whatever
        // overlay is in the slot. Close unless the tree shows a different overlay in the
        // session of this presenter. Without a readable tree, do nothing.
        let still_open = self
            .read_tree()
            .is_some_and(|t| t.may_close(&self.session, page));
        if !still_open {
            return;
        }
        let args = vec![
            "session".to_string(),
            "overlay".into(),
            "close".into(),
            "--target".into(),
            self.session.clone(),
        ];
        let _ = self.run(&args);
    }

    fn signal_waiting(&mut self) {
        // The status command of ngterm is not checked: ngterm gets the same command through
        // the name table, but no pane id.
        let restore = self.read_tree().map_or_else(
            || tree::STATUS_UNKNOWN.to_string(),
            |t| t.status_to_restore(&self.session),
        );
        self.restore_status = Some(restore);
        self.set_status("blocked");
    }

    fn clear_waiting(&mut self) {
        if let Some(state) = self.restore_status.take() {
            self.set_status(&state);
        }
    }

    fn ask_again(&mut self) -> bool {
        self.run_ask_again()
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
mod tests;

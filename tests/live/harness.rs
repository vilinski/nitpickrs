//! Helpers of the live test: a guard for the sessions and helper processes, the wrapper of
//! `agtermctl` that adds a scenario to a page, and the runs of the real `nitpickrs` binary.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::Value;

const PRELUDE_JS: &str = include_str!("prelude.js");
const SCENARIO_JS: &str = include_str!("scenario.js");
const REVIEW_SCENARIO_JS: &str = include_str!("review_scenario.js");
const SESSION_PLACEHOLDER: &str = "__SESSION_ID__";
const MODE_PLACEHOLDER: &str = "__MODE__";

/// The longest wait for the end of one `nitpickrs` run.
pub const RUN_LIMIT: Duration = Duration::from_secs(40);
const REALIZED_LIMIT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(200);

/// The wrapper that goes first in `PATH`. For each argument after `--html` it appends the
/// scenario file to that page file, then it runs the real program.
const WRAPPER: &str = "#!/bin/sh
prev=\"\"
for a in \"$@\"; do
  if [ \"$prev\" = \"--html\" ] && [ -n \"$NP_LIVE_SCENARIO\" ]; then
    cat \"$NP_LIVE_SCENARIO\" >> \"$a\"
  fi
  prev=\"$a\"
done
exec \"$NP_LIVE_AGTERMCTL\" \"$@\"
";

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// The result of one finished `nitpickrs` run.
pub struct Ask {
    /// The exit code, or `None` when a signal ended the process.
    pub code: Option<i32>,
    /// The standard output without the end of line.
    pub stdout: String,
    /// The standard error.
    pub stderr: String,
}

struct Running {
    child: Child,
    out: PathBuf,
    err: PathBuf,
}

/// Owns everything that one test starts. `Drop` closes it all, also after a failed assertion.
pub struct Live {
    real: PathBuf,
    dir: PathBuf,
    caffeinate: Option<Child>,
    sessions: Vec<String>,
    runs: Vec<Running>,
}

/// The path of a file in `tests/fixtures`.
pub fn fixture_path(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// Finds a program in `PATH`.
fn which(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

/// Runs the real `agtermctl` with `--json` and returns the `result` of its reply.
fn ctl(real: &Path, args: &[&str]) -> Result<Value, String> {
    let out = Command::new(real)
        .args(args)
        .arg("--json")
        .output()
        .map_err(|e| format!("cannot run agtermctl: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let reply: Value = serde_json::from_str(text.trim()).map_err(|e| {
        format!(
            "agtermctl {args:?}: no JSON reply ({e}): {text} {}",
            String::from_utf8_lossy(&out.stderr)
        )
    })?;
    if reply["ok"] == Value::Bool(true) {
        Ok(reply["result"].clone())
    } else {
        Err(format!("agtermctl {args:?} failed: {reply}"))
    }
}

/// The object with this id and a `realized` field, at any depth.
fn find_session(node: &Value, id: &str) -> Option<Value> {
    match node {
        Value::Object(map) => {
            if map.get("id").and_then(Value::as_str) == Some(id) && map.contains_key("realized") {
                return Some(node.clone());
            }
            map.values().find_map(|v| find_session(v, id))
        }
        Value::Array(items) => items.iter().find_map(|v| find_session(v, id)),
        _ => None,
    }
}

impl Live {
    /// Starts the guard: finds `agtermctl`, checks that agterm answers, writes the wrapper and
    /// wakes the display.
    ///
    /// # Panics
    ///
    /// Panics with a clear text when `agtermctl` is not in `PATH` or agterm does not answer.
    /// It also panics when the closed lid puts the Mac to sleep.
    pub fn new() -> Self {
        super::clamshell::stop_when_closed(super::clamshell::read_lid());
        let real = which("agtermctl").unwrap_or_else(|| {
            panic!("the live check needs a running agterm: `agtermctl` is not in PATH")
        });
        if let Err(e) = ctl(&real, &["tree"]) {
            panic!("the live check needs a running agterm: `agtermctl tree` failed: {e}");
        }
        let dir = std::env::temp_dir().join(format!(
            "np-live-dir-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(dir.join("bin")).expect("create the temp directory");
        let wrapper = dir.join("bin/agtermctl");
        fs::write(&wrapper, WRAPPER).expect("write the wrapper");
        fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).expect("chmod wrapper");
        // agterm starts no terminal while the display sleeps, so wake it first.
        let caffeinate = Command::new("caffeinate")
            .args(["-d", "-u", "-t", "120"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok();
        Self {
            real,
            dir,
            caffeinate,
            sessions: Vec::new(),
            runs: Vec::new(),
        }
    }

    /// All sessions of all open windows. `tree` lists only the frontmost window by default.
    fn trees(&self) -> Result<Vec<Value>, String> {
        let windows = ctl(&self.real, &["window", "list"])?;
        let mut trees = Vec::new();
        for w in windows["windows"].as_array().map_or(&[][..], Vec::as_slice) {
            if w["open"] == Value::Bool(false) {
                continue;
            }
            let Some(id) = w["id"].as_str() else { continue };
            trees.push(ctl(&self.real, &["tree", "--window", id])?);
        }
        Ok(trees)
    }

    /// The tree entry of a session, in any open window.
    ///
    /// # Panics
    ///
    /// Panics when agterm cannot list its windows.
    pub fn session(&self, id: &str) -> Option<Value> {
        self.lookup(id).unwrap_or_else(|e| panic!("{e}"))
    }

    fn lookup(&self, id: &str) -> Result<Option<Value>, String> {
        Ok(self.trees()?.iter().find_map(|t| find_session(t, id)))
    }

    /// Creates a background session that sleeps and waits until it has a terminal.
    ///
    /// # Panics
    ///
    /// Panics when agterm cannot create the session or starts no terminal for it.
    pub fn new_session(&mut self) -> String {
        let name = format!(
            "np-live-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        );
        let cwd = self.dir.to_string_lossy().into_owned();
        let made = ctl(
            &self.real,
            &[
                "session",
                "new",
                "--name",
                &name,
                "--cwd",
                &cwd,
                "--no-select",
                "--command",
                "/bin/sleep 300",
            ],
        )
        .unwrap_or_else(|e| panic!("cannot create the session {name}: {e}"));
        let id = made["id"]
            .as_str()
            .unwrap_or_else(|| panic!("no session id in {made}"))
            .to_string();
        self.sessions.push(id.clone());
        let end = Instant::now() + REALIZED_LIMIT;
        while Instant::now() < end {
            if self
                .session(&id)
                .is_some_and(|s| s["realized"] == Value::Bool(true))
            {
                return id;
            }
            sleep(POLL);
        }
        panic!(
            "agterm started no terminal for the session {name} within {} s: \
             the display may be asleep or locked",
            REALIZED_LIMIT.as_secs()
        );
    }

    /// Checks that a session belongs to this guard.
    ///
    /// # Panics
    ///
    /// Panics when the session is foreign.
    fn own(&self, session: &str) {
        assert!(
            self.sessions.iter().any(|s| s == session),
            "foreign session"
        );
    }

    /// The pane id of the left pane of a session of this guard.
    ///
    /// # Panics
    ///
    /// Panics when the session is foreign, or its tree entry has no left pane with a `paneID`.
    fn pane_id(&self, session: &str) -> String {
        self.own(session);
        let entry = self
            .session(session)
            .unwrap_or_else(|| panic!("session {session} is not in the tree of agterm"));
        entry["surfaces"]
            .as_array()
            .and_then(|list| list.iter().find(|s| s["kind"] == "left"))
            .and_then(|s| s["paneID"].as_str())
            .unwrap_or_else(|| panic!("the session {session} has no left pane id: {entry}"))
            .to_string()
    }

    /// Starts `nitpickrs COMMAND FIXTURE ARGS...` against `session`. `command` is `ask` or
    /// `review`, and it picks the scenario script. `mode` is the mode of that script, or `None`
    /// for a page without a script. Returns the handle for `wait`.
    ///
    /// # Panics
    ///
    /// Panics when the files cannot be written or the binary cannot start.
    pub fn spawn(
        &mut self,
        command: &str,
        session: &str,
        fixture: &str,
        mode: Option<&str>,
        args: &[&str],
    ) -> usize {
        let n = self.runs.len();
        let pane = self.pane_id(session);
        let out = self.dir.join(format!("run-{n}.out"));
        let err = self.dir.join(format!("run-{n}.err"));
        let path = format!(
            "{}:{}",
            self.dir.join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_nitpickrs"));
        cmd.arg(command)
            .arg(fixture_path(fixture))
            .args(args)
            .env("PATH", path)
            .env("AGTERM_ENABLED", "1")
            .env("AGTERM_SESSION_ID", session)
            // The pane of the test session, never the pane that runs cargo: the status signal
            // of the presenter must not reach a pane of the owner.
            .env("AGTERM_PANE_ID", pane)
            .env("NP_LIVE_AGTERMCTL", &self.real)
            .env_remove("NGTERM_ENABLED")
            .env_remove("NGTERM_SESSION_ID")
            .env_remove("NGTERM_PANE_ID")
            .env_remove("NP_LIVE_SCENARIO")
            .stdin(Stdio::null())
            .stdout(fs::File::create(&out).expect("create the stdout file"))
            .stderr(fs::File::create(&err).expect("create the stderr file"));
        if let Some(mode) = mode {
            let template = if command == "review" {
                REVIEW_SCENARIO_JS
            } else {
                SCENARIO_JS
            };
            let js = format!("{PRELUDE_JS}{template}")
                .replace(SESSION_PLACEHOLDER, session)
                .replace(MODE_PLACEHOLDER, mode);
            let file = self.dir.join(format!("scenario-{n}.html"));
            fs::write(&file, format!("<script>\n{js}</script>\n")).expect("write the scenario");
            cmd.env("NP_LIVE_SCENARIO", file);
        }
        let child = cmd.spawn().expect("start nitpickrs");
        self.runs.push(Running { child, out, err });
        n
    }

    /// Waits for the end of a run, at most `limit`. On a timeout it kills the process and panics
    /// with its output.
    ///
    /// # Panics
    ///
    /// Panics when the run does not end within `limit`.
    pub fn wait(&mut self, run: usize, limit: Duration) -> Ask {
        let end = Instant::now() + limit;
        let r = &mut self.runs[run];
        let code = loop {
            if let Some(status) = r.child.try_wait().expect("wait for nitpickrs") {
                break status.code();
            }
            if Instant::now() >= end {
                let _ = r.child.kill();
                let _ = r.child.wait();
                let ask = read_ask(r, None);
                panic!(
                    "nitpickrs did not end within {} s\nstdout: {}\nstderr: {}",
                    limit.as_secs(),
                    ask.stdout,
                    ask.stderr
                );
            }
            sleep(Duration::from_millis(50));
        };
        read_ask(r, code)
    }

    /// Runs `nitpickrs COMMAND` like `spawn` and waits for its end.
    pub fn run(
        &mut self,
        command: &str,
        session: &str,
        fixture: &str,
        mode: Option<&str>,
        args: &[&str],
    ) -> Ask {
        let run = self.spawn(command, session, fixture, mode, args);
        self.wait(run, RUN_LIMIT)
    }

    /// Waits until the session shows an HTML page in the state `loaded`.
    ///
    /// # Panics
    ///
    /// Panics when the page is not loaded within 20 s.
    pub fn wait_loaded(&self, session: &str) {
        let end = Instant::now() + REALIZED_LIMIT;
        while Instant::now() < end {
            let loaded = self
                .session(session)
                .and_then(|s| s["htmlOverlays"].as_array().cloned())
                .is_some_and(|o| o.iter().any(|p| p["state"] == "loaded"));
            if loaded {
                return;
            }
            sleep(POLL);
        }
        panic!("the page of session {session} is not loaded after 20 s");
    }

    /// True while the session has an overlay. It waits up to 3 s for a closing overlay.
    pub fn has_overlay(&self, session: &str) -> bool {
        let end = Instant::now() + Duration::from_secs(3);
        loop {
            let open = self
                .session(session)
                .is_none_or(|s| s["overlay"] == Value::Bool(true));
            if !open || Instant::now() >= end {
                return open;
            }
            sleep(POLL);
        }
    }

    /// Waits until the session shows an `ask` dialog and returns its id.
    ///
    /// # Panics
    ///
    /// Panics when no dialog shows within `limit`.
    pub fn wait_dialog(&self, session: &str, limit: Duration) -> String {
        let end = Instant::now() + limit;
        while Instant::now() < end {
            let id = self
                .session(session)
                .and_then(|s| s["ask"]["id"].as_str().map(String::from));
            if let Some(id) = id {
                return id;
            }
            sleep(POLL);
        }
        panic!(
            "the session {session} shows no dialog after {} s",
            limit.as_secs()
        );
    }

    /// Cancels a dialog without a button, as a person who does not answer.
    ///
    /// # Panics
    ///
    /// Panics when agterm refuses the command.
    pub fn cancel_dialog(&self, id: &str) {
        ctl(&self.real, &["ask", "cancel", id]).unwrap_or_else(|e| panic!("{e}"));
    }

    /// Closes the overlay of a session of this guard, as the close button of the panel does.
    ///
    /// # Panics
    ///
    /// Panics when the session does not belong to this guard or agterm refuses the command.
    pub fn close_overlay(&self, session: &str) {
        self.own(session);
        ctl(
            &self.real,
            &["session", "overlay", "close", "--target", session],
        )
        .unwrap_or_else(|e| panic!("{e}"));
    }

    /// Sets the status of a session of this guard with `agtermctl session status`.
    ///
    /// # Panics
    ///
    /// Panics when the session does not belong to this guard or agterm refuses the command.
    pub fn set_status(&self, session: &str, state: &str) {
        self.own(session);
        ctl(
            &self.real,
            &["session", "status", state, "--target", session],
        )
        .unwrap_or_else(|e| panic!("{e}"));
    }

    /// Kills the runs, closes the sessions and removes the temp directory and the helper process.
    /// The names of the sessions that agterm still lists afterwards are returned.
    pub fn finish(&mut self) -> Vec<String> {
        for r in &mut self.runs {
            let _ = r.child.kill();
            let _ = r.child.wait();
        }
        self.runs.clear();
        let mut left = Vec::new();
        for id in std::mem::take(&mut self.sessions) {
            let _ = ctl(&self.real, &["session", "close", "--target", &id]);
            let end = Instant::now() + Duration::from_secs(5);
            while self.lookup(&id).ok().flatten().is_some() && Instant::now() < end {
                sleep(POLL);
            }
            if let Some(s) = self.lookup(&id).ok().flatten() {
                left.push(s["name"].as_str().unwrap_or(&id).to_string());
            }
        }
        if let Some(mut c) = self.caffeinate.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        let _ = fs::remove_dir_all(&self.dir);
        left
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

fn read_ask(r: &Running, code: Option<i32>) -> Ask {
    let read = |p: &Path| fs::read_to_string(p).unwrap_or_default();
    Ask {
        code,
        stdout: read(&r.out).trim_end().to_string(),
        stderr: read(&r.err),
    }
}

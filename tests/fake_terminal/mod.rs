//! A review with the real program and a fake `agtermctl`, or with `--http`. The test plays the page.

use std::cell::RefCell;
use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

pub const PLAN: &str = "## Storage\n\nKeep logs.\n";
/// The fake terminal: it logs its calls, keeps the address of the page and the state of it.
pub const TERMINAL: &str = r#"#!/bin/sh
cd "$(dirname "$0")"
echo "$*" >> calls
case "$*" in
  "session overlay open "*)
    [ -e taken ] && { echo '{"ok":false,"error":"overlay already open"}'; exit 1; }
    rm -f dismissed; echo "$5" > url; echo '{"ok":true,"result":{"pageID":"p1"}}' ;;
  "session overlay result "*)
    [ -e broken ] && { echo '{"ok":false,"error":"no answer"}'; exit 1; }
    state=pending; [ -e dismissed ] && state=dismissed
    echo '{"ok":true,"result":{"pageOutcome":{"outcome":"'$state'"}}}' ;;
  "session overlay close "*) touch dismissed; echo '{"ok":true}' ;;
  "tree --json") echo '{"ok":true,"result":{"tree":{"workspaces":[]}}}' ;;
  *) echo '{"ok":true}' ;;
esac
"#;

pub struct Review {
    dir: tempfile::TempDir,
    /// The caller shows the page.
    http: bool,
    /// The address that the terminal got, and the path of the page behind it.
    opened: RefCell<(String, String)>,
}

pub fn until<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(value) = f() {
            return value;
        }
        assert!(Instant::now() < end, "no {what} after 10 s");
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl Review {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("agtermctl");
        fs::write(&program, TERMINAL).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(dir.path().join("plan.md"), PLAN).unwrap();
        Self {
            dir,
            http: false,
            opened: RefCell::default(),
        }
    }

    /// A review with `--http`.
    pub fn http() -> Self {
        let mut review = Self::new();
        review.http = true;
        review
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub fn call(&self) -> Child {
        self.command("review").spawn().unwrap()
    }

    /// Starts a call with `--http` and waits for its address of the page. From now on the test
    /// opens the page there.
    pub fn web_call(&self) -> Child {
        let mut call = self.call();
        let mut line = Vec::new();
        let stderr = call.stderr.as_mut().unwrap();
        while line.last() != Some(&b'\n') {
            let mut byte = [0];
            stderr.read_exact(&mut byte).unwrap();
            line.push(byte[0]);
        }
        let line = String::from_utf8(line).unwrap();
        let url = line.strip_prefix("nitpickrs: page ").unwrap();
        fs::write(self.path("url"), url).unwrap();
        call
    }

    pub fn command(&self, name: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nitpickrs"));
        command
            .arg(name)
            .arg(self.path("plan.md").canonicalize().unwrap())
            .env("HOME", self.dir.path())
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.dir.path().display()),
            )
            .env("AGTERM_ENABLED", "1")
            .env("AGTERM_SESSION_ID", "fake")
            .env_remove("AGTERM_PANE_ID")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if self.http {
            command.arg("--http");
        }
        command
    }

    /// The address and the token of the calls from the file of the server.
    pub fn entry(&self) -> Value {
        serde_json::from_slice(&fs::read(self.registry().remove(0)).unwrap()).unwrap()
    }

    /// The address of the open page: the host and the path.
    pub fn page(&self) -> (String, String) {
        let url = until("page", || {
            fs::read_to_string(self.path("url"))
                .ok()
                .filter(|u| u.ends_with('\n'))
        });
        let (host, path) = url
            .trim()
            .strip_prefix("http://")
            .and_then(|u| u.split_once('/'))
            .unwrap();
        let mut opened = self.opened.borrow_mut();
        if opened.0 != url {
            let (status, location) = exchange(host, "GET", &format!("/{path}"), "", "Location");
            assert_eq!(status, 303);
            *opened = (url.clone(), location);
        }
        (host.into(), opened.1.clone())
    }

    pub fn send(&self, method: &str, route: &str, body: &str) -> (u16, String) {
        let (host, path) = self.page();
        request(&host, method, &format!("{path}{route}"), body)
    }

    pub fn view(&self) -> Value {
        let (status, body) = self.send("GET", "state/0/0", "");
        assert_eq!(status, 200);
        serde_json::from_str(&body).unwrap()
    }

    /// Waits until the page shows the agent in this state.
    pub fn agent(&self, state: &str) {
        until(state, || (self.view()["agent"] == state).then_some(()));
    }

    pub fn note(&self, id: &str, text: &str) {
        let version = self.view()["version"].clone();
        let note = json!({ "id": id, "version": version, "at": "h2:Storage/p1", "quote": "Keep logs.", "note": text });
        assert_eq!(self.send("POST", "note", &note.to_string()).0, 200);
    }

    pub fn edit(&self, source: &str) -> u64 {
        let version = self.view()["version"].as_u64().unwrap();
        fs::write(self.path("plan.md"), source).unwrap();
        until("new version", || {
            self.view()["version"].as_u64().filter(|v| *v > version)
        })
    }

    pub fn registry(&self) -> Vec<PathBuf> {
        fs::read_dir(self.path(".cache/nitpickrs")).map_or_else(
            |_| Vec::new(),
            |files| {
                let files = files.map(|f| f.unwrap().path());
                files
                    .filter(|f| f.extension().is_some_and(|e| e == "json"))
                    .collect()
            },
        )
    }

    /// The page and the server are gone.
    pub fn assert_over(&self) {
        let (host, _) = self.page();
        until("end of the server", || TcpStream::connect(&host).err());
        assert_eq!(self.registry(), Vec::<PathBuf>::new());
        let closed = self.http || self.path("dismissed").exists();
        assert!(closed, "the overlay is open");
    }
}

/// A failed test must not leave a server behind.
impl Drop for Review {
    fn drop(&mut self) {
        let _ = fs::write(self.path("dismissed"), "");
        for file in self.registry() {
            let entry: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
            let _ = Command::new("kill").arg(entry["pid"].to_string()).status();
        }
    }
}

pub fn request(host: &str, method: &str, path: &str, body: &str) -> (u16, String) {
    exchange(host, method, path, body, "")
}

/// Sends a request and returns the status, and the named header or else the body.
pub fn exchange(host: &str, method: &str, path: &str, body: &str, header: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(host).unwrap();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    let (head, body) = reply.split_once("\r\n\r\n").unwrap();
    let mut headers = head.lines().filter_map(|l| l.split_once(": "));
    let value = headers.find(|(name, _)| *name == header);
    (
        head[9..12].parse().unwrap(),
        value.map_or(body, |(_, value)| value).into(),
    )
}

/// Waits for the end of a call: the exit code, the JSON and stderr.
pub fn end(mut call: Child) -> (i32, Value, String) {
    until("end of the call", || call.try_wait().unwrap());
    let out = call.wait_with_output().unwrap();
    (
        out.status.code().unwrap(),
        serde_json::from_slice(&out.stdout).unwrap_or(Value::Null),
        String::from_utf8(out.stderr).unwrap(),
    )
}

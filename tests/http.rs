//! End-to-end tests of `--http`: they run the real binary without a terminal session and talk to
//! its server over TCP, or run the real page bridge in Node.js.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, Command, Output, Stdio};
use std::time::{Duration, Instant};

const ANSWER: &str = r#"{"q1":["redis"],"note":"only for \"production\", größer"}"#;

/// The binary without the variables of a terminal session.
fn command(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpickrs"));
    command
        .args(args)
        .env_remove("AGTERM_ENABLED")
        .env_remove("AGTERM_SESSION_ID")
        .env_remove("AGTERM_PANE_ID")
        .env_remove("NGTERM_ENABLED")
        .env_remove("NGTERM_SESSION_ID")
        .env_remove("NGTERM_PANE_ID");
    command
}

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// A running `nitpickrs --http`. The drop stops a program that a failed test leaves.
struct Page {
    child: Child,
    stderr: BufReader<ChildStderr>,
    url: String,
    /// `127.0.0.1:<port>`
    host: String,
    /// `/<token>/`
    path: String,
}

impl Page {
    fn open(command: &str, file: &str) -> Self {
        let mut child = self::command(&[command, &fixture(file), "--http"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stderr = BufReader::new(child.stderr.take().unwrap());
        let mut line = String::new();
        stderr.read_line(&mut line).unwrap();
        let url = line
            .strip_prefix("nitpickrs: page ")
            .and_then(|l| l.strip_suffix('\n'))
            .unwrap_or_else(|| panic!("unexpected line: {line:?}"))
            .to_owned();
        let (host, path) = url
            .strip_prefix("http://")
            .and_then(|rest| rest.split_once('/'))
            .unwrap();
        Self {
            child,
            stderr,
            host: host.to_owned(),
            path: format!("/{path}"),
            url,
        }
    }

    /// Sends a request with the right `Host` to a path below the token.
    fn send(&self, method: &str, route: &str, body: &str) -> (u16, String) {
        let path = format!("{}{route}", self.path);
        self.raw(&format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nContent-Length: {}\r\n\r\n{body}",
            self.host,
            body.len()
        ))
    }

    /// Sends the bytes of a request and returns the status and the whole reply.
    fn raw(&self, request: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(&self.host).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        let status = reply.split(' ').nth(1).unwrap().parse().unwrap();
        (status, reply)
    }

    fn is_running(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    /// Waits for the end: the exit code, stdout, and stderr after the page line.
    fn end(mut self) -> (Option<i32>, String, String) {
        let deadline = Instant::now() + Duration::from_secs(10);
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < deadline, "the program does not end");
            std::thread::sleep(Duration::from_millis(20));
        };
        let (mut stdout, mut stderr) = (String::new(), String::new());
        let mut pipe = self.child.stdout.take().unwrap();
        pipe.read_to_string(&mut stdout).unwrap();
        self.stderr.read_to_string(&mut stderr).unwrap();
        (status.code(), stdout, stderr)
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Runs `ask` on the terminal path. A fake `agtermctl` says that the page submitted `value`.
fn ask_in_terminal(value: &str) -> Output {
    let dir: PathBuf = [env!("CARGO_TARGET_TMPDIR"), "fake-agterm"]
        .iter()
        .collect();
    fs::create_dir_all(&dir).unwrap();
    let reply = serde_json::json!({
        "ok": true,
        "result": { "pageOutcome": { "outcome": "submitted", "value": value } },
    });
    fs::write(dir.join("result.json"), reply.to_string()).unwrap();
    let script = r#"#!/bin/sh
case "$*" in
  "session overlay open "*) echo '{"ok":true,"result":{"pageID":"p1"}}' ;;
  "session overlay result "*) cat "$(dirname "$0")/result.json" ;;
  *) exit 1 ;;
esac
"#;
    let program = dir.join("agtermctl");
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    command(&["ask", &fixture("ask.md")])
        .env("AGTERM_ENABLED", "1")
        .env("AGTERM_SESSION_ID", "fake")
        .env("PATH", format!("{}:/usr/bin:/bin", dir.display()))
        .output()
        .unwrap()
}

#[test]
fn http_ask_prints_the_same_json_as_the_terminal() {
    let page = Page::open("ask", "ask.md");
    assert_eq!(page.send("POST", "submit", ANSWER).0, 200);
    let (code, stdout, stderr) = page.end();
    let terminal = ask_in_terminal(ANSWER);
    assert_eq!(
        stdout,
        "{\"status\":\"answered\",\"a\":{\"q1\":[\"redis\"],\
         \"note\":\"only for \\\"production\\\", größer\"}}\n"
    );
    assert_eq!(stdout.as_bytes(), terminal.stdout);
    assert_eq!((code, terminal.status.code()), (Some(0), Some(0)));
    assert_eq!(stderr, "", "stderr has only the page line");
}

#[test]
fn http_ask_returns_several_answers() {
    let page = Page::open("ask", "ask-visuals.md");
    let (status, html) = page.send("GET", "", "");
    assert_eq!(status, 200);
    for part in [
        "<div class=\"context\">",
        "diagram-block",
        "src=\"data:image/png;base64,",
        "name=\"q1\"",
        "name=\"q2\"",
    ] {
        assert!(html.contains(part), "the page has no {part}");
    }
    let value = r#"{"q1":["tabs"],"q2":["at-once","undo-for-10-seconds"],"note":"both"}"#;
    assert_eq!(page.send("POST", "submit", value).0, 200);
    let (code, stdout, stderr) = page.end();
    assert_eq!(
        stdout,
        format!("{{\"status\":\"answered\",\"a\":{value}}}\n")
    );
    assert_eq!((code, stderr.as_str()), (Some(0), ""));
}

#[test]
fn http_review_returns_the_posted_notes() {
    let page = Page::open("review", "review.md");
    let notes = r#"[{"at":"h2:Rollout/p1","quote":"DNS","note":"who owns this?"}]"#;
    let value = format!(r#"{{"done":true,"notes":{notes}}}"#);
    assert_eq!(page.send("POST", "submit", &value).0, 200);
    let (code, stdout, _) = page.end();
    assert_eq!(
        stdout,
        format!("{{\"status\":\"reviewed\",\"notes\":{notes}}}\n")
    );
    assert_eq!(code, Some(0));
}

#[test]
fn http_dismiss_exits_2() {
    for (command, file) in [("ask", "ask.md"), ("review", "review.md")] {
        let page = Page::open(command, file);
        assert_eq!(page.send("POST", "close", "").0, 200);
        let (code, stdout, _) = page.end();
        assert_eq!(stdout, "{\"status\":\"dismissed\"}\n");
        assert_eq!(code, Some(2));
    }
}

/// The page has text in progress in both cases, so the terminal path would show its dialog.
#[test]
fn http_timeout_exits_4() {
    let page = Page::open("ask", "ask.md");
    let value = r#"{"timeout":true,"q1":["redis"],"note":"not re"}"#;
    assert_eq!(page.send("POST", "submit", value).0, 200);
    let (code, stdout, _) = page.end();
    assert_eq!(stdout, "{\"status\":\"timeout\"}\n");
    assert_eq!(code, Some(4));

    let page = Page::open("review", "review.md");
    let notes = r#"[{"at":"h2:Rollout/p1","quote":"DNS","note":"not re"}]"#;
    let value = format!(r#"{{"done":false,"notes":{notes},"draft":0}}"#);
    assert_eq!(page.send("POST", "submit", &value).0, 200);
    let (code, stdout, _) = page.end();
    assert_eq!(
        stdout,
        format!("{{\"status\":\"timeout\",\"notes\":{notes}}}\n")
    );
    assert_eq!(code, Some(4));
}

#[test]
fn http_rejects_a_wrong_token_and_host() {
    let mut page = Page::open("ask", "ask.md");
    let (host, path) = (page.host.clone(), page.path.clone());
    let port = host.split_once(':').unwrap().1;
    let wrong = format!("/{}/", "0".repeat(32));
    let submit = |path: &str, headers: &str| {
        format!("POST {path}submit HTTP/1.1\r\n{headers}Content-Length: 2\r\n\r\n{{}}")
    };
    let own = format!("Host: {host}\r\n");
    let cases = [
        (404, format!("GET / HTTP/1.1\r\n{own}\r\n")),
        (404, format!("GET {wrong} HTTP/1.1\r\n{own}\r\n")),
        (404, format!("GET {path}other HTTP/1.1\r\n{own}\r\n")),
        (404, submit(&wrong, &own)),
        (403, format!("GET {path} HTTP/1.1\r\n\r\n")),
        (403, submit(&path, "Host: evil.example\r\n")),
        (403, submit(&path, &format!("Host: localhost:{port}\r\n"))),
        (403, submit(&path, "Host: 127.0.0.1\r\n")),
        (400, submit(&path, &format!("{own}Host: evil.example\r\n"))),
        (405, format!("GET {path}submit HTTP/1.1\r\n{own}\r\n")),
        (405, format!("GET {path}close HTTP/1.1\r\n{own}\r\n")),
        (405, format!("POST {path} HTTP/1.1\r\n{own}\r\n")),
        (
            411,
            format!("POST {path}submit HTTP/1.1\r\n{own}Transfer-Encoding: chunked\r\n\r\n"),
        ),
        (
            413,
            format!("POST {path}submit HTTP/1.1\r\n{own}Content-Length: 1048577\r\n\r\n"),
        ),
        (
            400,
            format!(
                "GET {path} HTTP/1.1\r\n{own}X: {}\r\n\r\n",
                "x".repeat(20_000)
            ),
        ),
        (400, "\r\n".into()),
    ];
    for (status, request) in cases {
        let shown: String = request.chars().take(200).collect();
        let (got, reply) = page.raw(&request);
        assert_eq!(got, status, "{shown}");
        assert!(reply.ends_with("\r\n\r\n"), "a refusal has no body");
    }
    assert!(page.is_running(), "a refused request must not end the run");
    // The page still takes the right answer.
    assert_eq!(page.send("POST", "submit", ANSWER).0, 200);
    assert_eq!(page.end().0, Some(0));
}

#[test]
fn http_serves_the_page_at_the_stderr_url() {
    let mut page = Page::open("ask", "ask.md");
    let (host, path) = (page.host.clone(), page.path.clone());
    let port = host.strip_prefix("127.0.0.1:").unwrap();
    assert!(port.parse::<u16>().unwrap() > 0);
    let token = path.trim_matches('/');
    assert_eq!(token.len(), 32);
    assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));

    // A silent connection, as browsers open them, does not block the page. The server drops it
    // after 10 seconds, so a blocked load would take that long.
    let _silent = TcpStream::connect(&host).unwrap();
    for _ in 0..2 {
        let start = Instant::now();
        let (status, reply) = page.send("GET", "", "");
        assert_eq!(status, 200);
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the silent connection blocked the page"
        );
        let (head, body) = reply.split_once("\r\n\r\n").unwrap();
        assert!(head.contains("Content-Type: text/html; charset=utf-8"));
        assert!(head.contains(&format!("Content-Length: {}", body.len())));
        // `ask` has a default of 90 seconds: the same page as the terminal path writes.
        let source = fs::read_to_string(fixture("ask.md")).unwrap();
        let question = nitpickrs::question::parse(&source).unwrap();
        assert_eq!(body, nitpickrs::page::render(&question, 90, None));
    }
    assert!(page.is_running(), "a load of the page is no answer");
}

#[test]
fn http_page_bridge_posts_submit_and_close() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let ends = [
        (
            "submit",
            0,
            "{\"status\":\"answered\",\"a\":{\"q1\":[\"redis\"],\"note\":\"größer\"}}\n",
        ),
        ("close", 2, "{\"status\":\"dismissed\"}\n"),
    ];
    for (action, exit, json) in ends {
        let page = Page::open("ask", "ask.md");
        let out = Command::new("node")
            .arg(root.join("tests/http_bridge.js"))
            .arg(root.join("assets/bridge.js"))
            .args([page.url.as_str(), action])
            .output()
            .unwrap_or_else(|e| {
                panic!(
                    "Node.js not found: cannot start `node` ({e}); \
                     the HTTP bridge checks need it in PATH"
                )
            });
        assert!(
            out.status.success(),
            "{action}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let (code, stdout, _) = page.end();
        assert_eq!((code, stdout.as_str()), (Some(exit), json));
    }
}

#[test]
fn http_bridge_test_fails_without_node() {
    common::assert_fails_without_node("http_page_bridge_posts_submit_and_close");
}

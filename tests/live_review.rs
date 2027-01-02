//! Tests of the live review with the real program and a fake `agtermctl`. The test plays the page:
//! it sends the same requests as `assets/live.js`.

mod fake_terminal;
#[path = "live_review/http.rs"]
mod http;

use std::fs;
use std::io::{Read as _, Write as _};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use fake_terminal::{PLAN, Review, end, request, until};
use serde_json::{Value, json};

#[test]
fn a_review_from_the_first_message_to_the_approval() {
    let r = Review::new();
    let call = r.call();
    r.agent("waits");
    let (status, html) = r.send("GET", "", "");
    assert_eq!(status, 200);
    assert!(html.contains("<main id=\"live\">"));
    assert!(r.view()["html"].as_str().unwrap().contains("Keep logs."));
    r.note("1", "How long?");
    let first = json!({ "at": "h2:Storage/p1", "quote": "Keep logs.", "note": "How long?" });
    let (code, out, _) = end(call);
    assert_eq!(
        (code, out),
        (0, json!({ "status": "noted", "notes": [first] }))
    );
    r.agent("works");

    // The agent did not write the message: it comes again.
    let (_, out, _) = end(r.call());
    assert_eq!(out["notes"][0]["again"], true);

    // The next call waits, because the plan has the message now.
    let open = "<!-- nitpickrs:open -->\n> 💬 You · How long?\n> 🤖 Agent · 3 days?\n<!-- /nitpickrs -->\n";
    fs::write(r.path("plan.md"), format!("{PLAN}\n{open}")).unwrap();
    let call = r.call();
    r.agent("waits");
    let view = r.view();
    assert_eq!(view["messages"], json!([]));
    assert!(!view["html"].as_str().unwrap().contains("Reply"));
    let (status, reason) = r.send("POST", "approve", &view["version"].to_string());
    assert_eq!(status, 409);
    assert!(reason.contains("1 discussion is open"), "{reason}");

    let version = r.edit(&format!("{PLAN}\n{}", open.replace("open", "resolved")));
    assert_eq!(r.send("POST", "approve", &version.to_string()).0, 200);
    let (code, out, _) = end(call);
    assert_eq!(
        (code, out),
        (0, json!({ "status": "reviewed", "notes": [] }))
    );
    r.assert_over();
    let calls = fs::read_to_string(r.path("calls")).unwrap();
    assert!(calls.contains("--chromeless --js"), "{calls}");
    assert!(calls.contains("session status blocked"), "{calls}");
    assert!(
        calls.rfind("session status active") > calls.rfind("session status blocked"),
        "the status of the session does not come back: {calls}"
    );
}

#[test]
fn the_terminal_or_the_user_closes_the_page() {
    let r = Review::new();
    let call = r.call();
    r.agent("waits");
    fs::write(r.path("dismissed"), "").unwrap();
    let (code, out, _) = end(call);
    assert_eq!((code, out), (2, json!({ "status": "dismissed" })));
    r.assert_over();

    // No call waits when the user closes the page: the next call gets the end.
    let r = Review::new();
    let call = r.call();
    r.agent("waits");
    r.note("1", "a");
    end(call);
    r.note("2", "b");
    assert_eq!(r.send("POST", "close", "").0, 200);
    let (code, out, _) = end(r.call());
    assert_eq!(code, 2);
    assert_eq!(out["notes"][0]["again"], true);
    assert_eq!(out["notes"][1]["note"], "b");
    r.assert_over();
}

#[test]
fn a_second_call_fails_and_a_stopped_call_loses_nothing() {
    let r = Review::new();
    let mut call = r.call();
    r.agent("waits");
    let (code, _, error) = end(r.call());
    assert_eq!(code, 1);
    assert!(error.contains("another call already waits"), "{error}");
    call.kill().unwrap();
    call.wait().unwrap();
    // The server can still believe that the stopped call waits.
    let call = r.call();
    std::thread::sleep(Duration::from_millis(100));
    r.note("1", "kept");
    let (code, out, error) = end(call);
    assert_eq!(code, 0, "{error}");
    assert_eq!(out["notes"][0]["note"], "kept");
}

/// The process ids of all descendants of a process.
fn descendants(pid: u32) -> Vec<u32> {
    let out = Command::new("pgrep")
        .args(["-P", &pid.to_string()])
        .output()
        .unwrap();
    let children = String::from_utf8(out.stdout).unwrap();
    let children = children.lines().map(|l| l.parse().unwrap());
    children
        .flat_map(|c| [vec![c], descendants(c)].concat())
        .collect()
}

/// Claude Code stops a hook together with all its descendants.
#[test]
fn the_server_survives_when_the_agent_kills_the_process_tree_of_the_call() {
    let r = Review::new();
    let mut call = r.call();
    r.agent("waits");
    for pid in descendants(call.id()) {
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
    }
    call.kill().unwrap();
    call.wait().unwrap();
    r.agent("works");
    r.note("1", "kept");
    let (code, out, error) = end(r.call());
    assert_eq!(code, 0, "{error}");
    assert_eq!(out["notes"][0]["note"], "kept");
}

#[test]
fn a_call_that_stops_before_it_reads_the_reply_loses_nothing() {
    let r = Review::new();
    let mut call = r.call();
    r.agent("waits");
    call.kill().unwrap();
    call.wait().unwrap();
    r.agent("works");
    let (host, _) = r.page();
    let token = r.entry()["token"].as_str().unwrap().to_owned();
    // This call gets the whole reply, but it ends without the confirmation.
    let lose = || request(&host, "POST", &format!("/{token}/wait"), "");
    r.note("1", "kept");
    assert!(lose().1.contains("kept"));
    let (_, out, _) = end(r.call());
    assert_eq!(out["notes"][0]["note"], "kept");
    assert_eq!(out["notes"][0].get("again"), None);
    assert_eq!(r.send("POST", "close", "").0, 200);
    assert!(lose().1.contains("dismissed"));
    assert_eq!(end(r.call()).1["status"], "dismissed");
    r.assert_over();
}

#[test]
fn of_2_first_calls_only_1_starts_a_server() {
    let r = Review::new();
    let mut calls = [r.call(), r.call()];
    let failed = until("end of a call", || {
        calls
            .iter_mut()
            .position(|c| c.try_wait().unwrap().is_some())
    });
    let [one, two] = calls;
    let (failed, waiting) = if failed == 0 { (one, two) } else { (two, one) };
    let (code, _, error) = end(failed);
    assert_eq!(code, 1, "{error}");
    assert!(error.contains("another call already waits"), "{error}");
    let calls = fs::read_to_string(r.path("calls")).unwrap();
    assert_eq!(calls.matches("overlay open").count(), 1);
    assert_eq!(r.send("POST", "close", "").0, 200);
    assert_eq!(end(waiting).0, 2);
}

#[test]
fn a_server_without_its_first_call_serves_the_next_one() {
    let r = Review::new();
    let mut server = r.command("serve-review").spawn().unwrap();
    drop(server.stdout.take());
    until("server", || (!r.registry().is_empty()).then_some(()));
    let call = r.call();
    r.agent("waits");
    let calls = fs::read_to_string(r.path("calls")).unwrap();
    assert_eq!(calls.matches("overlay open").count(), 1);
    assert_eq!(r.send("POST", "close", "").0, 200);
    assert_eq!(end(call).0, 2);
    server.wait().unwrap();
    r.assert_over();
}

#[test]
fn a_terminal_without_an_answer_ends_the_review_with_the_reason() {
    let r = Review::new();
    let call = r.call();
    r.agent("waits");
    fs::write(r.path("broken"), "").unwrap();
    let (code, out, error) = end(call);
    assert_eq!((code, out), (2, json!({ "status": "dismissed" })));
    assert!(error.contains("no answer"), "{error}");
}

#[test]
fn an_invalid_mark_ends_only_the_call() {
    let r = Review::new();
    let call = r.call();
    r.agent("waits");
    r.note("1", "a");
    end(call);
    fs::write(
        r.path("plan.md"),
        "Text\n\n<!-- nitpickrs:open -->\n> 💬 a\n",
    )
    .unwrap();
    let (code, _, error) = end(r.call());
    assert_eq!(code, 1);
    assert!(error.contains("line 3"), "{error}");
    assert!(r.view()["html"].as_str().unwrap().contains("Keep logs."));
}

#[test]
fn an_approval_counts_only_for_the_text_that_the_user_saw() {
    let r = Review::new();
    let mut call = r.call();
    r.agent("waits");
    call.kill().unwrap();
    call.wait().unwrap();
    r.agent("works");
    // The file changed, and the page does not show it yet.
    fs::write(r.path("plan.md"), "Other text.\n").unwrap();
    let (status, reason) = r.send("POST", "approve", "1");
    assert_eq!(status, 409, "{reason}");
    until("other text", || (r.view()["version"] == 2).then_some(()));
    let version = r.edit(PLAN).to_string();
    assert_eq!(r.send("POST", "approve", &version).0, 200);
    until("closed overlay", || {
        r.path("dismissed").exists().then_some(())
    });
    let (old, _) = r.page();
    fs::write(r.path("plan.md"), "Other text.\n").unwrap();
    let call = r.call();
    until("new page", || (r.page().0 != old).then_some(()));
    r.agent("waits");
    assert!(r.view()["html"].as_str().unwrap().contains("Other text."));
    assert_eq!(r.send("POST", "approve", "1").0, 200);
    assert_eq!(end(call).1["status"], "reviewed");
    r.assert_over();
}

#[test]
fn a_dead_server_is_replaced_and_a_taken_overlay_is_an_error() {
    let r = Review::new();
    let call = r.call();
    r.agent("waits");
    let file = r.registry().remove(0);
    let entry: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    Command::new("kill")
        .args(["-9", &entry["pid"].to_string()])
        .status()
        .unwrap();
    let (code, _, error) = end(call);
    assert_eq!(code, 1, "{error}");
    // Another program got the port of the dead server and never answers.
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut entry = entry;
    entry["address"] = other.local_addr().unwrap().to_string().into();
    fs::write(&file, entry.to_string()).unwrap();
    fs::write(r.path("taken"), "").unwrap();
    let (code, _, error) = end(r.call());
    assert_eq!(code, 3);
    assert!(error.contains("overlay slot"), "{error}");
    assert_eq!(r.registry(), Vec::<PathBuf>::new());
    fs::remove_file(r.path("taken")).unwrap();
    let old = r.page();
    let call = r.call();
    until("new page", || (r.page() != old).then_some(()));
    r.agent("waits");
    assert_eq!(r.send("POST", "close", "").0, 200);
    assert_eq!(end(call).0, 2);
}

#[test]
fn the_page_cannot_act_as_the_agent() {
    let r = Review::new();
    let call = r.call();
    r.agent("waits");
    let (host, page) = r.page();
    let url = fs::read_to_string(r.path("url")).unwrap();
    let ticket = url.trim().rsplit('/').nth(1).unwrap().to_owned();
    assert!(!page.contains(&ticket));
    let entry = r.entry();
    let token = entry["token"].as_str().unwrap();
    for (status, method, path) in [
        (404, "GET", format!("/{ticket}/state/0/0")),
        (404, "POST", format!("/{ticket}/")),
        (404, "POST", format!("{page}wait")),
        (404, "GET", format!("/{token}/")),
        (404, "POST", format!("/{token}/approve")),
        (404, "GET", "/".into()),
        (404, "POST", format!("{page}other")),
        (404, "GET", format!("{page}state/x/0")),
        (405, "GET", format!("{page}approve")),
        (405, "GET", format!("/{token}/wait")),
        (400, "POST", format!("{page}note")),
        (400, "POST", format!("{page}approve")),
    ] {
        assert_eq!(
            request(&host, method, &path, "").0,
            status,
            "{method} {path}"
        );
    }
    let mut stream = TcpStream::connect(&host).unwrap();
    write!(stream, "GET {page} HTTP/1.1\r\nHost: evil.example\r\n\r\n").unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    assert!(reply.starts_with("HTTP/1.1 403"), "{reply}");
    // The address of the terminal command works only 1 time: somebody else can have read it.
    assert_eq!(request(&host, "GET", &format!("/{ticket}/"), "").0, 404);
    let (code, _, error) = end(call);
    assert_eq!(code, 2);
    assert!(error.contains("opened 2 times"), "{error}");
    r.assert_over();
}

#[test]
fn an_approval_from_somebody_else_does_not_count() {
    let r = Review::new();
    let mut call = r.call();
    r.agent("waits");
    call.kill().unwrap();
    call.wait().unwrap();
    r.agent("works");
    assert_eq!(r.send("POST", "approve", "1").0, 200);
    // Now the real web view asks for its address.
    let url = fs::read_to_string(r.path("url")).unwrap();
    let (host, _) = r.page();
    let path = url.trim().split_once(&host).unwrap().1;
    assert_eq!(request(&host, "GET", path, "").0, 404);
    let (code, out, error) = end(r.call());
    assert_eq!((code, out), (2, json!({ "status": "dismissed" })));
    assert!(error.contains("opened 2 times"), "{error}");
}

#[test]
fn a_call_that_cannot_print_loses_nothing() {
    let r = Review::new();
    // Not a closed pipe: a process of another test can inherit its other end, and it stays open.
    let (_ours, theirs) = UnixStream::pair().unwrap();
    theirs.shutdown(Shutdown::Write).unwrap();
    let mut command = r.command("review");
    let mut call = command.stdout(OwnedFd::from(theirs)).spawn().unwrap();
    r.agent("waits");
    r.note("1", "kept");
    until("end of the call", || call.try_wait().unwrap());
    let (_, out, _) = end(r.call());
    assert_eq!(out["notes"][0]["note"], "kept");
    assert_eq!(out["notes"][0].get("again"), None);
}

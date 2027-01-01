//! Tests of `review --http`: the caller shows the page, and no terminal tells that it closed.

use std::fs;
use std::io::{BufReader, Read as _, Write as _};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::fake_terminal::{PLAN, Review, end, request};

/// Opens the request for the next change, as an open page always has one.
fn follow(r: &Review) -> TcpStream {
    let (host, path) = r.page();
    let view = r.view();
    let mut stream = TcpStream::connect(&host).unwrap();
    write!(
        stream,
        "GET {path}state/{}/{} HTTP/1.1\r\nHost: {host}\r\n\r\n",
        view["rev"], view["version"]
    )
    .unwrap();
    stream
}

fn url(r: &Review) -> String {
    fs::read_to_string(r.path("url")).unwrap()
}

#[test]
fn the_page_of_the_caller_stays_open_between_the_calls() {
    let r = Review::http();
    let call = r.web_call();
    r.agent("waits");
    let (host, page) = r.page();
    let first_url = url(&r);
    assert!(r.send("GET", "", "").1.contains("<main id=\"live\">"));
    r.note("1", "How long?");
    let (code, out, error) = end(call);
    let note = json!({ "at": "h2:Storage/p1", "quote": "Keep logs.", "note": "How long?" });
    assert_eq!(
        (code, out),
        (0, json!({ "status": "noted", "notes": [note] }))
    );
    assert_eq!(error, "", "stderr has only the address");

    // The next call gives a new address for the same page.
    let done = "<!-- nitpickrs:resolved -->\n> 💬 How long?\n> 🤖 3 days.\n<!-- /nitpickrs -->\n";
    fs::write(r.path("plan.md"), format!("{PLAN}\n{done}")).unwrap();
    let call = r.web_call();
    assert_ne!(url(&r), first_url);
    assert_eq!(r.page(), (host.clone(), page.clone()));
    let state = request(&host, "GET", &format!("{page}state/0/0"), "").1;
    assert!(state.contains("3 days."), "the open page still works");
    let version = r.view()["version"].to_string();
    assert_eq!(r.send("POST", "approve", &version).0, 200);
    let (code, out, _) = end(call);
    assert_eq!(
        (code, out),
        (0, json!({ "status": "reviewed", "notes": [] }))
    );
    r.assert_over();
    assert!(!r.path("calls").exists(), "no call to the terminal");
}

#[test]
fn a_closed_page_ends_the_review() {
    let r = Review::http();
    let mut call = r.web_call();
    r.agent("waits");
    let page = follow(&r);
    std::thread::sleep(Duration::from_secs(1));
    // The page loads again: the connection of the old page breaks, and a new one comes.
    drop(page);
    let page = follow(&r);
    std::thread::sleep(Duration::from_secs(6));
    // Not with a view: the server would take it for a second page.
    assert!(call.try_wait().unwrap().is_none(), "the page is open");
    let closed = Instant::now();
    drop(page);
    let (code, out, _) = end(call);
    assert_eq!((code, out), (2, json!({ "status": "dismissed" })));
    assert!(closed.elapsed() > Duration::from_secs(4));
    r.assert_over();
}

#[test]
fn a_review_that_is_over_has_no_address() {
    let r = Review::http();
    let mut call = r.web_call();
    r.agent("waits");
    call.kill().unwrap();
    call.wait().unwrap();
    r.agent("works");
    r.note("1", "last");
    assert_eq!(r.send("POST", "close", "").0, 200);
    assert_eq!(r.view()["end"], "dismissed", "another open page also stops");
    let (code, out, error) = end(r.call());
    assert_eq!((code, error.as_str()), (2, ""));
    assert_eq!(out["notes"][0]["note"], "last");
    r.assert_over();
}

#[test]
fn an_approval_of_another_text_gives_the_address_of_a_new_review() {
    let r = Review::http();
    let mut call = r.web_call();
    r.agent("waits");
    call.kill().unwrap();
    call.wait().unwrap();
    r.agent("works");
    let (old, _) = r.page();
    assert_eq!(r.send("POST", "approve", "1").0, 200);
    fs::write(r.path("plan.md"), "Other text.\n").unwrap();
    let call = r.web_call();
    assert_ne!(r.page().0, old);
    assert!(r.view()["html"].as_str().unwrap().contains("Other text."));
    assert_eq!(r.send("POST", "close", "").0, 200);
    assert_eq!(end(call).0, 2);
}

#[test]
fn an_address_opened_2_times_ends_the_review() {
    let r = Review::http();
    let call = r.web_call();
    r.agent("waits");
    let (host, _) = r.page();
    let url = url(&r);
    let path = url.trim().split_once(&host).unwrap().1;
    assert_eq!(request(&host, "GET", path, "").0, 404);
    let (code, _, error) = end(call);
    assert_eq!(code, 2);
    assert!(error.contains("opened 2 times"), "{error}");
    r.assert_over();
}

#[test]
fn nobody_can_use_the_page_after_its_address_was_opened_2_times() {
    let r = Review::http();
    let mut call = r.web_call();
    r.agent("waits");
    let (host, page) = r.page();
    call.kill().unwrap();
    call.wait().unwrap();
    r.agent("works");
    r.note("1", "from the page");
    let waiting = follow(&r);
    std::thread::sleep(Duration::from_millis(300));
    let url = url(&r);
    let path = url.trim().split_once(&host).unwrap().1;
    assert_eq!(request(&host, "GET", path, "").0, 404);
    let mut text = String::new();
    BufReader::new(waiting).read_to_string(&mut text).unwrap();
    assert!(text.starts_with("HTTP/1.1 410"), "an open request: {text}");
    let note = json!({ "id": "2", "version": 1, "at": "h2:Storage/p1", "note": "late" });
    for (method, route, body) in [
        ("GET", "", String::new()),
        ("GET", "state/0/0", String::new()),
        ("POST", "note", note.to_string()),
        ("POST", "approve", "1".into()),
    ] {
        let (status, text) = request(&host, method, &format!("{page}{route}"), &body);
        assert_eq!(
            (status, text.as_str()),
            (410, "The review is over."),
            "{route}"
        );
    }
    let (code, out, error) = end(r.call());
    assert_eq!(code, 2);
    assert_eq!(out["notes"].as_array().unwrap().len(), 1, "{out}");
    assert_eq!(out["notes"][0]["note"], "from the page");
    assert!(error.contains("opened 2 times"), "{error}");
}

/// A caller in a terminal session and a caller without one get the same review.
#[test]
fn the_key_is_only_the_plan() {
    let r = Review::http();
    let call = r.web_call();
    r.agent("waits");
    let mut other = r.command("review");
    let other = other
        .env_remove("AGTERM_ENABLED")
        .env_remove("AGTERM_SESSION_ID");
    let (code, _, error) = end(other.spawn().unwrap());
    assert_eq!(code, 1);
    assert!(error.contains("another call already waits"), "{error}");
    assert_eq!(r.entry()["session"], "");
    assert_eq!(r.send("POST", "close", "").0, 200);
    assert_eq!(end(call).0, 2);
}

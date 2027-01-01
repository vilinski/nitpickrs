use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{End, Incoming, Live, Refusal};

const PLAN: &str = "## Storage\n\nKeep logs.\n\nKeep backups.\n";

struct Review {
    live: Live,
    now: Instant,
}

impl Review {
    fn new(source: &str) -> Self {
        let now = Instant::now();
        let live = Live::new(source.into(), now).unwrap();
        Self { live, now }
    }

    fn send(&mut self, id: &str, at: &str, note: &str) {
        self.send_for(self.live.version, id, at, note).unwrap();
    }

    fn send_for(&mut self, version: u64, id: &str, at: &str, note: &str) -> Result<u64, Refusal> {
        let message =
            json!({ "id": id, "version": version, "at": at, "quote": "Keep", "note": note });
        self.live
            .send(serde_json::from_value::<Incoming>(message).unwrap())
    }

    /// Sends a message that a call gets at once.
    fn give(&mut self, id: &str, at: &str, note: &str) {
        self.send(id, at, note);
        self.call();
    }

    /// The ids of the messages that the plan does not contain.
    fn pending(&self) -> Vec<String> {
        let view = self.view();
        let ids = view["messages"].as_array().unwrap().iter();
        ids.map(|m| m["id"].as_str().unwrap().into()).collect()
    }

    /// 1 whole call: its output, or `Null` when it would wait.
    fn call(&mut self) -> Value {
        assert!(self.live.begin_call(self.now));
        let output = self.live.output();
        self.live.end_call(self.now);
        output.map_or(Value::Null, |p| serde_json::from_str(&p.line).unwrap())
    }

    fn view(&self) -> Value {
        serde_json::from_str(&self.live.view(0)).unwrap()
    }

    fn approve(&mut self) -> Result<(), Refusal> {
        let source = self.live.source.clone();
        self.live.approve(self.live.version, &source)
    }
}

fn thread(status: &str, lines: &[&str]) -> String {
    let lines = lines.join("\n> ");
    format!("<!-- nitpickrs:{status} -->\n> {lines}\n<!-- /nitpickrs -->\n")
}

#[test]
fn a_message_comes_once_when_the_agent_writes_it_into_the_plan() {
    let mut r = Review::new(PLAN);
    assert_eq!(r.call(), Value::Null);
    r.send("1", "h2:Storage/p1", " How long?\nDays?  ");
    assert_eq!(
        r.call(),
        json!({ "status": "noted", "notes": [
            { "at": "h2:Storage/p1", "quote": "Keep", "note": "How long?\nDays?" }
        ] })
    );
    assert_eq!(r.view()["messages"][0]["stage"], "taken");
    let talk = thread("open", &["💬 You · How long? Days?", "🤖 Agent · 3 days."]);
    r.live.update(&format!("{PLAN}\n{talk}"));
    assert_eq!(r.view()["messages"], json!([]));
    assert_eq!(r.call(), Value::Null);
}

#[test]
fn a_message_that_is_not_in_the_plan_comes_1_more_time() {
    let mut r = Review::new(PLAN);
    r.send("1", "h2:Storage/p1", "why");
    assert_eq!(r.call()["notes"][0].get("again"), None);
    r.send("2", "h2:Storage/p2", "new");
    let second = r.call();
    assert_eq!(second["notes"][0]["again"], true);
    assert_eq!(second["notes"][1].get("again"), None);
    assert_eq!(r.call()["notes"][0]["note"], "new");
    assert_eq!(r.view()["messages"][0]["stage"], "missed");
    assert_eq!(r.call(), Value::Null);
    // A message that the agent lost 2 times does not block the approval.
    assert_eq!(r.approve(), Ok(()));
}

#[test]
fn an_old_copy_of_the_text_confirms_nothing() {
    let first = thread("resolved", &["💬 You · yes", "🤖 Agent · done"]);
    let mut r = Review::new(&format!("{PLAN}\n{first}"));
    r.give("1", "h2:Storage/p1", "yes");
    r.give("2", "h2:Storage/p2", "yes");
    r.live.update(&format!("{PLAN}\nMore.\n\n{first}"));
    assert_eq!(r.view()["messages"].as_array().unwrap().len(), 2);
    let second = thread("open", &["💬 yes"]);
    r.live.update(&format!("{PLAN}\n{first}\n{second}"));
    assert_eq!(r.pending(), ["1"]);
}

#[test]
fn of_2_equal_messages_the_plan_confirms_the_one_at_its_place() {
    let talk = thread("open", &["💬 Why?", "🤖 So."]);
    for (at_first, at_second) in [
        ("h2:Storage/p1", "h2:Storage/p2"),
        ("h2:Storage", "h2:Storage/p2"),
    ] {
        let mut r = Review::new(PLAN);
        r.give("1", at_first, "Why?");
        r.give("2", at_second, "Why?");
        r.live.update(&format!("{PLAN}\n{talk}"));
        assert_eq!(r.pending(), ["1"]);
    }
    // A reply in a discussion belongs to this discussion.
    let (one, two) = (thread("open", &["💬 a"]), thread("open", &["💬 b"]));
    let mut r = Review::new(&format!("{PLAN}\n{one}\n{two}"));
    r.give("1", "h2:Storage/d1", "Why?");
    r.give("2", "h2:Storage/d2", "Why?");
    let two = thread("open", &["💬 b", "💬 Why?"]);
    r.live.update(&format!("{PLAN}\n{one}\n{two}"));
    assert_eq!(r.pending(), ["1"]);
}

#[test]
fn a_message_that_no_call_got_is_not_in_the_plan() {
    let talk = thread("open", &["💬 why", "🤖 so"]);
    let mut r = Review::new(PLAN);
    r.send("1", "h2:Storage/p2", "why");
    // The agent writes the same text on its own.
    r.live.update(&format!("{PLAN}\n{talk}"));
    assert_eq!(r.pending(), ["1"]);
    assert_eq!(r.call()["notes"][0]["note"], "why");
    r.live.update(&format!("More.\n\n{PLAN}\n{talk}"));
    assert_eq!(r.pending(), ["1"], "the old lines confirm nothing later");
    let both = thread("open", &["💬 why", "🤖 so", "💬 why", "🤖 as above"]);
    r.live.update(&format!("{PLAN}\n{both}"));
    assert_eq!(r.pending(), Vec::<String>::new());

    // A call that stopped after its output can have given the message to the agent.
    let mut r = Review::new(PLAN);
    r.send("1", "h2:Storage/p2", "why");
    assert!(r.live.begin_call(r.now));
    assert!(r.live.output().is_some());
    r.live.undelivered();
    r.live.end_call(r.now);
    r.live.update(&format!("{PLAN}\n{talk}"));
    assert_eq!(r.pending(), Vec::<String>::new());
}

#[test]
fn a_shared_line_counts_only_for_the_copies_that_the_plan_has() {
    let old = thread("resolved", &["💬 a", "🤖 ok"]);
    let mut r = Review::new(&format!("{old}\n{PLAN}"));
    r.give("1", "h2:Storage/p2", "a");
    r.give("2", "h2:Storage/p2", "a\nb");
    // This edit removes the old copy and adds the long message.
    let long = thread("open", &["💬 a", "💬 b"]);
    r.live.update(&format!("{PLAN}\n{long}"));
    assert_eq!(r.pending(), ["1"]);
    let both = thread("open", &["💬 a", "💬 b", "🤖 ok", "💬 a"]);
    r.live.update(&format!("{PLAN}\n{both}"));
    assert_eq!(r.pending(), Vec::<String>::new());
}

#[test]
fn a_removed_copy_does_not_count_for_a_later_message() {
    let talk = thread("resolved", &["💬 yes", "🤖 ok"]);
    let mut r = Review::new(&format!("{PLAN}\n{talk}"));
    r.live.update(PLAN);
    r.give("1", "h2:Storage/p1", "yes");
    r.live.update(&format!("{PLAN}\n{talk}"));
    assert_eq!(r.pending(), Vec::<String>::new());
}

#[test]
fn an_edit_can_remove_an_old_copy_and_add_the_new_one() {
    let talk = thread("resolved", &["💬 yes", "🤖 ok"]);
    let mut r = Review::new(&format!("{talk}\n{PLAN}"));
    r.give("1", "h2:Storage/p2", "yes");
    // The old discussion changes its other text only: this confirms nothing.
    let edited = thread("resolved", &["💬 yes", "🤖 done"]);
    r.live.update(&format!("{edited}\n{PLAN}"));
    assert_eq!(r.pending(), ["1"]);
    r.live.update(&format!("{PLAN}\n{talk}"));
    assert_eq!(r.pending(), Vec::<String>::new());
}

#[test]
fn a_closed_page_does_not_return_a_message_that_is_in_the_plan() {
    let mut r = Review::new(PLAN);
    r.send("1", "h2:Storage/p2", "why");
    r.call();
    r.live.finish(End::Dismissed);
    r.live
        .update(&format!("{PLAN}\n{}", thread("open", &["💬 why", "🤖 so"])));
    assert_eq!(r.call(), json!({ "status": "dismissed" }));
}

#[test]
fn a_lost_output_does_not_count() {
    let mut r = Review::new(PLAN);
    r.send("1", "h2:Storage/p1", "why");
    for again in [None, None] {
        assert!(r.live.begin_call(r.now));
        let line = r.live.output().unwrap().line;
        let out: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(out["notes"][0].get("again"), again);
        r.live.undelivered();
        r.live.end_call(r.now);
    }
    assert_eq!(r.call()["notes"][0].get("again"), None);
    assert_eq!(r.call()["notes"][0]["again"], true);
}

#[test]
fn a_message_for_an_older_version_is_refused_once() {
    let mut r = Review::new(PLAN);
    r.send("1", "h2:Storage/p1", "why");
    r.live.update(&format!("New.\n\n{PLAN}"));
    assert_eq!(
        r.send_for(1, "2", "h2:Storage/p1", "b"),
        Err(Refusal::Changed)
    );
    assert!(r.send_for(1, "1", "h2:Storage/p1", "why").is_ok());
    assert_eq!(r.pending(), ["1"]);
}

#[test]
fn a_long_message_can_be_several_lines_in_the_plan() {
    let mut r = Review::new(PLAN);
    r.give("1", "h2:Storage/p1", "one · two\n\nthree");
    let talk = thread("open", &["💬 You · one · two", "💬 You · three"]);
    r.live.update(&format!("{PLAN}\n{talk}"));
    assert_eq!(r.view()["messages"], json!([]));
}

#[test]
fn each_line_of_the_plan_confirms_1_message() {
    // A message of 2 lines directly after another message of the user.
    let mut r = Review::new(&format!("{PLAN}\n{}", thread("open", &["💬 You · first"])));
    r.give("1", "h2:Storage/d1", "a\nb");
    let lines = ["💬 You · first", "💬 You · a", "💬 You · b"];
    r.live
        .update(&format!("{PLAN}\n{}", thread("open", &lines)));
    assert_eq!(r.pending(), Vec::<String>::new());

    // The first line of a long message is not the short message.
    let mut r = Review::new(PLAN);
    r.give("1", "h2:Storage/p2", "a");
    r.give("2", "h2:Storage/p2", "a\nb");
    let long = thread("open", &["💬 a", "💬 b"]);
    r.live.update(&format!("{PLAN}\n{long}"));
    assert_eq!(r.pending(), ["1"]);
    r.live.update(&format!("More.\n\n{PLAN}\n{long}"));
    assert_eq!(r.pending(), ["1"]);
    let both = thread("open", &["💬 a", "💬 b", "🤖 ok", "💬 a"]);
    r.live.update(&format!("{PLAN}\n{both}"));
    assert_eq!(r.pending(), Vec::<String>::new());
}

#[test]
fn a_message_after_the_end_comes_with_it_or_is_refused() {
    let mut r = Review::new(PLAN);
    r.live.finish(End::Dismissed);
    r.send("1", "h2:Storage/p1", "late");
    assert_eq!(r.approve(), Err(Refusal::Over));
    assert_eq!(r.call()["notes"][0]["note"], "late");
    assert_eq!(r.send_for(1, "2", "h2:Storage/p1", "b"), Err(Refusal::Over));
    let mut r = Review::new(PLAN);
    assert_eq!(r.approve(), Ok(()));
    assert_eq!(r.send_for(1, "1", "h2:Storage/p1", "b"), Err(Refusal::Over));
}

#[test]
fn a_discussion_below_a_diagram_belongs_to_the_diagram_or_its_parts() {
    let plan = "## A\n\n```mermaid\nflowchart TD\n    X --> Y\n```\n";
    for at in ["h2:A/diagram1", "h2:A/diagram1/node:X"] {
        let mut r = Review::new(plan);
        r.give("1", "h2:A", "Why?");
        r.give("2", at, "Why?");
        r.live
            .update(&format!("{plan}\n{}", thread("open", &["💬 Why?"])));
        assert_eq!(r.pending(), ["1"], "{at}");
    }
}

#[test]
fn a_message_of_very_many_lines_is_found() {
    let mut r = Review::new(PLAN);
    r.give("1", "h2:Storage/p2", &"a\n".repeat(100_000));
    let lines = vec!["💬 a"; 100_000];
    r.live
        .update(&format!("{PLAN}\n{}", thread("open", &lines)));
    assert_eq!(r.pending(), Vec::<String>::new());
}

#[test]
fn a_long_message_with_another_last_line_is_compared_fast() {
    let mut r = Review::new(PLAN);
    r.give("1", "h2:Storage/p2", &format!("{}end", "a\n".repeat(60)));
    let mut lines = vec!["💬 a"; 60];
    lines.push("💬 other");
    let talk = thread("open", &lines);
    let (done, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        r.live.update(&format!("{PLAN}\n{talk}"));
        done.send(r.pending()).unwrap();
    });
    let pending = wait.recv_timeout(Duration::from_secs(5)).expect("no hang");
    assert_eq!(pending, ["1"]);
}

#[test]
fn a_line_that_2_messages_share_confirms_only_1_of_them() {
    let mut r = Review::new(PLAN);
    r.give("1", "h2:Storage/p2", "a\nb");
    r.give("2", "h2:Storage/p2", "b\nc");
    let talk = thread("open", &["💬 a", "💬 b", "💬 c"]);
    r.live.update(&format!("{PLAN}\n{talk}"));
    assert_eq!(r.pending().len(), 1);
}

#[test]
fn an_approval_that_was_taken_back_does_not_come_again() {
    let mut r = Review::new(PLAN);
    assert_eq!(r.approve(), Ok(()));
    assert!(r.live.begin_call(r.now));
    assert!(r.live.output().unwrap().line.contains("reviewed"));
    r.live.revoke();
    r.live.finish(End::Dismissed);
    r.live.undelivered();
    r.live.end_call(r.now);
    assert_eq!(r.call(), json!({ "status": "dismissed" }));
}

#[test]
fn a_repeated_request_adds_no_second_message() {
    let mut r = Review::new(PLAN);
    r.send("1", "h2:Storage/p1", "why");
    r.send("1", "h2:Storage/p1", "why");
    r.send("2", "h2:Storage/p1", "  ");
    assert_eq!(r.call()["notes"].as_array().unwrap().len(), 1);
}

#[test]
fn a_waiting_message_follows_its_block() {
    let mut r = Review::new(PLAN);
    r.send("1", "h2:Storage/p2", "why");
    r.live
        .update("## Storage\n\nNew.\n\nKeep logs.\n\nKeep backups.\n");
    assert_eq!(r.call()["notes"][0]["at"], "h2:Storage/p3");
    // The block is gone: the address stays.
    r.live.update("## Storage\n\nNew.\n");
    assert_eq!(r.call()["notes"][0]["at"], "h2:Storage/p3");
}

#[test]
fn a_malformed_mark_keeps_the_last_version() {
    let mut r = Review::new(PLAN);
    r.live.update("<!-- nitpickrs:open -->\n> 💬 no end");
    assert_eq!(r.view()["version"], 1);
    r.live.update("Other.");
    assert_eq!(r.view()["version"], 2);
    assert!(Live::new("<!-- nitpickrs:open -->".into(), r.now).is_err());
}

#[test]
fn approval_needs_a_plan_without_waiting_messages_and_open_discussions() {
    let mut r = Review::new(&format!("{PLAN}\n{}", thread("open", &["💬 why"])));
    let reason = r.approve().unwrap_err().to_string();
    assert!(reason.starts_with("1 discussion is open."), "{reason}");
    assert_eq!(r.view()["ready"], false);
    r.live.update(&format!(
        "{PLAN}\n{}",
        thread("resolved", &["💬 why", "🤖 ok"])
    ));
    assert_eq!(r.view()["ready"], true);
    r.give("1", "h2:Storage/p1", "wait");
    let reason = r.approve().unwrap_err().to_string();
    assert!(
        reason.starts_with("1 message is not in the plan yet."),
        "{reason}"
    );
    // `clean` also refuses a resolved discussion without a reply of the agent.
    r.live
        .update(&format!("{PLAN}\n{}", thread("resolved", &["💬 wait"])));
    assert_eq!(r.approve(), Err(Refusal::Unanswered(1)));
    r.live.update(&format!(
        "{PLAN}\n{}",
        thread("resolved", &["💬 wait", "🤖 ok"])
    ));
    let source = r.live.source.clone();
    assert_eq!(r.live.approve(1, &source), Err(Refusal::Changed));
    assert_eq!(r.live.approve(r.live.version, PLAN), Err(Refusal::Changed));
    assert_eq!(r.approve(), Ok(()));
    assert_eq!(r.call(), json!({ "status": "reviewed", "notes": [] }));
    assert!(r.live.approved_other_text(PLAN));
}

#[test]
fn a_closed_page_returns_the_messages_that_the_agent_did_not_get() {
    let mut r = Review::new(PLAN);
    r.live.finish(End::Dismissed);
    assert_eq!(r.call(), json!({ "status": "dismissed" }));
    let mut r = Review::new(PLAN);
    r.send("1", "h2:Storage/p1", "why");
    r.live.finish(End::Dismissed);
    r.live.finish(End::Approved);
    assert!(r.live.begin_call(r.now));
    let output = r.live.output().unwrap();
    assert_eq!(output.code, 2);
    assert!(output.line.contains(r#""note":"why"}]"#), "{}", output.line);
}

#[test]
fn only_1_call_waits_and_the_page_knows_what_the_agent_does() {
    let mut r = Review::new(PLAN);
    assert!(r.live.begin_call(r.now));
    assert!(!r.live.begin_call(r.now));
    assert_eq!(r.view()["agent"], "waits");
    r.live.end_call(r.now);
    assert_eq!(r.view()["agent"], "works");
    let rev = r.live.rev();
    r.live.refresh(r.now + Duration::from_secs(119));
    assert_eq!(r.live.rev(), rev);
    r.live.refresh(r.now + Duration::from_secs(120));
    assert_eq!(r.view()["agent"], "silent");
    assert!(r.live.rev() > rev, "the page gets the change");
}

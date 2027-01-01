//! Writes the pages of `ask` and `review` to `target/pages/`, with a fake terminal and a fake server.
//!
//! The check role of hansolo opens these files in a browser without a window and adds pictures
//! to its report. A page of `ask` needs `window.agterm` to start: without it the page shows the
//! error "No terminal host found". The page of a review gets its plan from the server with `fetch`.
//! Both fakes come first in `<head>`, because the scripts of the page use them at their start.
//!
//! `review-queue.html` also gets a picture script directly before `</body>`. It opens the field of a
//! list item and starts a text, as a person does.

use std::path::PathBuf;

use nitpickrs::markdown::discussion;
use nitpickrs::page;
use nitpickrs::question;
use nitpickrs::review;
use serde_json::{Value, json};

/// The page does not send its answer by itself while somebody looks at the picture.
const TIMEOUT_SECS: u64 = 3600;

/// The fake terminal: `tree` gets an empty object, every other command gets `{ok: true}`.
const FAKE_TERMINAL: &str = "<script>\n\
    window.agterm = { request: (command) => Promise.resolve(command === 'tree' ? {} : { ok: true }) };\n\
    </script>\n";

/// The start of the fake server. It gives the page 1 version of the plan and then no change.
const FAKE_SERVER: &str = "window.fetch = (url) =>";

/// The picture script. The page shows the plan a moment after its start.
const PICTURE_SCRIPT: &str = "<script>\n\
(function start() {\n\
  var block = document.querySelector('[data-at=\"h2:Rollout/li4\"]');\n\
  if (!block) { setTimeout(start, 20); return; }\n\
  block.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));\n\
  var field = document.activeElement;\n\
  field.value = 'Check this step before the next one starts.';\n\
  field.dispatchEvent(new Event('input', { bubbles: true }));\n\
})();\n\
</script>\n";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture(name: &str) -> String {
    let path = root().join("tests/fixtures").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// Writes the page with a script directly after `<head>` to
/// `<CARGO_MANIFEST_DIR>/target/pages/<name>`.
///
/// The place is fixed, also when `CARGO_TARGET_DIR` points elsewhere: the rule of the check role
/// names it.
fn write_page(name: &str, html: &str, fake: &str) {
    assert_eq!(html.matches("<head>").count(), 1, "one <head> in the page");
    let html = html.replacen("<head>", &format!("<head>\n{fake}"), 1);
    let bridge = html.find("const nitpick").expect("bridge script");
    assert!(html.find(fake).expect("the fake") < bridge);
    let dir = root().join("target/pages");
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("create {}: {e}", dir.display()));
    let path = dir.join(name);
    std::fs::write(&path, html).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
}

/// The fake server for this plan and these messages.
fn fake_server(plan: &str, messages: &Value) -> String {
    let plan = discussion::review(&fixture(plan)).unwrap();
    let view = json!({
        "rev": 1,
        "version": 1,
        "html": plan.document.html,
        "clean": plan.preview,
        "messages": messages,
        "agent": "waits",
        "ready": messages == &json!([]),
    });
    // No text of the plan can end the script.
    let view = view.to_string().replace("</", "<\\/");
    format!(
        "<script>\n{FAKE_SERVER} url === 'state/0/0'\n  \
         ? Promise.resolve({{ ok: true, json: () => Promise.resolve({view}) }})\n  \
         : new Promise(() => {{}});\n</script>\n"
    )
}

#[test]
fn ask_page_has_the_fake_terminal() {
    let q = question::parse(&fixture("ask.md")).expect("parse ask.md");
    let html = page::render(&q, TIMEOUT_SECS, None);
    assert!(html.contains("type=\"radio\""));
    assert!(html.contains("Recommended"));
    write_page("ask.html", &html, FAKE_TERMINAL);
}

#[test]
fn ask_visuals_page_has_the_fake_terminal() {
    let dir = root().join("tests/fixtures");
    let q = question::parse_in(&fixture("ask-visuals.md"), &dir).expect("parse ask-visuals.md");
    assert_eq!(q.len(), 2);
    let html = page::render(&q, TIMEOUT_SECS, None);
    assert_eq!(html.matches("<div class=\"context\">").count(), 2);
    let diagram = "<div class=\"code-block diagram-block";
    assert_eq!(html.matches(diagram).count(), 3);
    assert_eq!(html.matches("<img src=\"data:image/").count(), 3);
    for name in ["q1", "q2"] {
        assert!(html.contains(&format!("name=\"{name}\"")), "{name}");
    }
    write_page("ask-visuals.html", &html, FAKE_TERMINAL);
}

#[test]
fn review_page_has_the_fake_server() {
    let server = fake_server("review.md", &json!([]));
    assert!(server.contains("Overview of the plan"));
    write_page("review.html", &review::render("Plan"), &server);
}

#[test]
fn review_queue_page_has_messages_and_an_open_field() {
    let messages = json!([
        { "id": "1", "at": "h2:Rollout/p1", "note": "Who switches the DNS, and when?", "stage": "taken" },
        { "id": "2", "at": "h2:Rollout/tr2", "note": "Is the count right?", "stage": "sent" },
    ]);
    let server = fake_server("review.md", &messages);
    for at in ["p1", "tr2", "li4"] {
        let block = format!("data-at=\\\"h2:Rollout/{at}\\\"");
        assert!(server.contains(&block), "no block {at}");
    }
    let html = review::render("Plan");
    assert_eq!(html.matches("</body>").count(), 1);
    let html = html.replacen("</body>", &format!("{PICTURE_SCRIPT}</body>"), 1);
    write_page("review-queue.html", &html, &server);
}

#[test]
fn review_page_with_discussions_has_the_fake_server() {
    let server = fake_server("discussion.md", &json!([]));
    assert!(server.contains("details open data-at=\\\"h2:Storage/d2\\\""));
    write_page("review-notes.html", &review::render("Plan"), &server);
}

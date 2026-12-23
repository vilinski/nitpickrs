//! Writes the pages of `ask` and `review` to `target/pages/`, with a fake terminal.
//!
//! The check role of hansolo opens these files in a browser without a window and adds pictures
//! to its report. A page needs `window.agterm` to start: without it the page shows the error
//! "No terminal host found". The fake terminal comes first in `<head>`, because
//! `assets/bridge.js` reads `window.agterm` once at its start.
//!
//! `review.html` also gets a picture script directly before `</body>`. It runs after the page
//! scripts and fills the page the way a person would: two queued notes (a paragraph and a table
//! row), the marked blocks, and an open note card at a list item. Without it the picture shows no
//! card, no queue and no marked block, because only the page script creates them. `ask.html` and
//! `review-notes.html` do not get the script.

use std::path::PathBuf;

use nitpickrs::answer::Note;
use nitpickrs::earlier::place;
use nitpickrs::markdown;
use nitpickrs::page;
use nitpickrs::question;
use nitpickrs::review;

/// The page does not send its notes by itself while somebody looks at the picture.
const TIMEOUT_SECS: u64 = 3600;
/// Same as the timeout: the page does not send its notes after idle time either.
const IDLE_SECS: u64 = 3600;

/// A marker that stands only in the fake terminal.
const MARK: &str = "window.agterm = { request:";

/// The fake terminal: `tree` gets an empty object, every other command gets `{ok: true}`.
const FAKE_TERMINAL: &str = "<script>\n\
    window.agterm = { request: (command) => Promise.resolve(command === 'tree' ? {} : { ok: true }) };\n\
    </script>\n";

/// A marker that stands only in the picture script of `review.html`.
const PICTURE_MARK: &str = "/* picture: queued notes and open card */";

/// The picture script of `review.html`. It is synchronous, so the picture never shows a
/// half-built state. The page script opens a card directly on a `keydown` with the key `Enter`
/// (a `mouseup` opens it only after a timer). The last card stays open.
const PICTURE_SCRIPT: &str = "<script>\n\
    /* picture: queued notes and open card */\n\
    (function () {\n\
      function open(address) {\n\
        const block = document.querySelector('[data-at=\"' + address + '\"]');\n\
        block.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));\n\
      }\n\
      function write(text) {\n\
        const field = document.getElementById('card-note');\n\
        field.value = text;\n\
        field.dispatchEvent(new Event('input', { bubbles: true }));\n\
      }\n\
      open('h1:Plan/p1');\n\
      write('Who reads this overview?');\n\
      document.getElementById('card-add').click();\n\
      open('h2:Rollout/tr2');\n\
      write('Is the count right?');\n\
      document.getElementById('card-add').click();\n\
      open('h2:Rollout/li1');\n\
      write('Who prepares this?');\n\
      window.scrollTo(0, 0);\n\
    })();\n\
    </script>\n";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture(name: &str) -> String {
    let path = root().join("tests/fixtures").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// Puts the fake terminal directly after `<head>`.
fn with_fake_terminal(html: &str) -> String {
    assert_eq!(html.matches("<head>").count(), 1, "one <head> in the page");
    html.replacen("<head>", &format!("<head>\n{FAKE_TERMINAL}"), 1)
}

/// Puts the picture script directly before `</body>`, so it runs after the page scripts.
fn with_picture_script(html: &str) -> String {
    assert_eq!(
        html.matches("</body>").count(),
        1,
        "one </body> in the page"
    );
    html.replacen("</body>", &format!("{PICTURE_SCRIPT}</body>"), 1)
}

/// Checks that the page has no picture script.
fn assert_no_picture_script(name: &str, file: &str) {
    assert!(
        !file.contains(PICTURE_MARK),
        "{name}: no picture script in this page"
    );
}

/// Writes the page to `<CARGO_MANIFEST_DIR>/target/pages/<name>` and returns what the file holds.
///
/// The place is fixed, also when `CARGO_TARGET_DIR` points elsewhere: the rule of the check role
/// names it.
fn write_page(name: &str, html: &str) -> String {
    let dir = root().join("target/pages");
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("create {}: {e}", dir.display()));
    let path = dir.join(name);
    std::fs::write(&path, with_fake_terminal(html))
        .unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// Checks the file that was read back: the fake terminal comes once, before the page scripts.
fn assert_fake_terminal_first(name: &str, file: &str) {
    assert_eq!(file.matches(MARK).count(), 1, "{name}: one fake terminal");
    let fake = file.find(MARK).expect("fake terminal");
    let head = file.find("<head>").expect("head");
    let bridge = file.find("const nitpick").expect("bridge script");
    assert!(head < fake, "{name}: the fake terminal follows <head>");
    assert!(
        fake < bridge,
        "{name}: the fake terminal comes before the bridge"
    );
    assert!(
        file.contains(&format!("<head>\n{FAKE_TERMINAL}")),
        "{name}: the fake terminal stands directly after <head>"
    );
}

fn note(at: &str, quote: Option<&str>, text: &str) -> Note {
    Note {
        at: at.into(),
        quote: quote.map(Into::into),
        note: text.into(),
    }
}

/// A small script at the end of `review-queue.html`. It uses the page as a person does, so the
/// picture shows the line of the section, the queue with two notes, the number of notes in the
/// top bar and an open card with a started text: a note for a block (a key), a note for a text
/// selection (a mouse up), and a third card with text that is not added.
const QUEUE_SCRIPT: &str = "<script>\n\
(function () {\n\
  var $ = function (id) { return document.getElementById(id); };\n\
  var at = function (a) { return document.querySelector('[data-at=\"' + a + '\"]'); };\n\
  var type = function (text) {\n\
    $('card-note').value = text;\n\
    $('card-note').dispatchEvent(new Event('input', { bubbles: true }));\n\
  };\n\
  var enter = function (el) { el.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); };\n\
  var step = [\n\
    function () { enter(at('h2:Rollout/p1')); type('Who switches the DNS, and when?'); $('card-add').click(); },\n\
    function () {\n\
      var p = at('h2:Rollout/p1');\n\
      var r = document.createRange();\n\
      r.setStart(p.firstChild, 12);\n\
      r.setEnd(p.firstChild, 22);\n\
      window.getSelection().removeAllRanges();\n\
      window.getSelection().addRange(r);\n\
      p.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }));\n\
    },\n\
    function () { type('Use steps of 10%, 50% and 100%.'); $('card-add').click(); },\n\
    function () { window.getSelection().removeAllRanges(); enter(at('h2:Rollout/li4')); type('Check this step before the next one starts.'); }\n\
  ];\n\
  step.forEach(function (fn, i) { setTimeout(fn, 50 * (i + 1)); });\n\
})();\n\
</script>\n";

fn review_page(notes: Vec<Note>) -> String {
    let doc = markdown::render(&fixture("review.md"));
    let placed = place(&doc, notes);
    review::render("Plan", &doc, &placed, TIMEOUT_SECS, IDLE_SECS, None)
}

#[test]
fn ask_page_has_the_fake_terminal() {
    let q = question::parse(&fixture("ask.md")).expect("parse ask.md");
    let file = write_page("ask.html", &page::render(&q, TIMEOUT_SECS, None));
    assert_fake_terminal_first("ask.html", &file);
    assert!(file.contains("type=\"radio\""));
    assert!(file.contains("Recommended"));
    assert_no_picture_script("ask.html", &file);
}

#[test]
fn ask_visuals_page_has_the_fake_terminal() {
    let dir = root().join("tests/fixtures");
    let q = question::parse_in(&fixture("ask-visuals.md"), &dir).expect("parse ask-visuals.md");
    assert_eq!(q.len(), 2);
    let file = write_page("ask-visuals.html", &page::render(&q, TIMEOUT_SECS, None));
    assert_fake_terminal_first("ask-visuals.html", &file);
    assert_eq!(file.matches("<div class=\"context\">").count(), 2);
    assert_eq!(
        file.matches("<div class=\"code-block diagram-block")
            .count(),
        3
    );
    assert_eq!(file.matches("<img src=\"data:image/").count(), 3);
    for name in ["q1", "q2"] {
        assert!(file.contains(&format!("name=\"{name}\"")), "{name}");
    }
    assert_no_picture_script("ask-visuals.html", &file);
}

#[test]
fn review_page_has_the_fake_terminal() {
    let file = write_page("review.html", &with_picture_script(&review_page(vec![])));
    assert_fake_terminal_first("review.html", &file);
    // The picture script stands once, after the page scripts, as the last script.
    assert_eq!(file.matches(PICTURE_MARK).count(), 1, "one picture script");
    let script = file.find(PICTURE_MARK).expect("picture script");
    let page_end = file
        .find("nitpick.watchSize()")
        .expect("end of the page script");
    assert!(
        page_end < script,
        "the picture script follows the page scripts"
    );
    assert_eq!(
        file.rfind("<script>").expect("last script") + "<script>\n".len(),
        script,
        "the picture script is the last script"
    );
    for address in ["h1:Plan/p1", "h2:Rollout/tr2", "h2:Rollout/li1"] {
        assert!(
            file.contains(&format!("data-at=\"{address}\"")),
            "the page has a block at {address}"
        );
    }
    assert!(file.contains(&format!("data-timeout=\"{TIMEOUT_SECS}\"")));
    assert!(file.contains("<div id=\"doc\">"));
    assert!(file.contains("Overview of the plan"));
    assert!(!file.contains("class=\"earlier\""));
    assert!(!file.contains("text changed"));
    assert!(!file.contains("Earlier notes without a matching block"));
}

#[test]
fn review_queue_page_has_two_notes_and_an_open_card() {
    let html = review_page(vec![]);
    assert_eq!(html.matches("</body>").count(), 1);
    let html = html.replacen("</body>", &format!("{QUEUE_SCRIPT}</body>"), 1);
    let file = write_page("review-queue.html", &html);
    assert_fake_terminal_first("review-queue.html", &file);
    assert!(file.contains(&format!("data-timeout=\"{TIMEOUT_SECS}\"")));
    // The small script comes after the page script, so the page has started when it runs.
    let page = file.find("const notes = []").expect("review script");
    let queue = file.find("Who switches the DNS").expect("queue script");
    assert!(page < queue);
    assert!(file.contains("<h2 data-at=\"h2:Rollout\""));
    assert!(file.contains("<p data-at=\"h2:Rollout/p1\""));
    assert!(file.contains("<li data-at=\"h2:Rollout/li4\""));
}

#[test]
fn review_page_with_earlier_notes_has_the_fake_terminal() {
    let file = write_page(
        "review-notes.html",
        &review_page(vec![
            // Placed: the block still holds the quote.
            note("h2:Rollout/p1", Some("switch DNS"), "Who switches it?"),
            // The block has the address, but its text no longer holds the quote.
            note(
                "h1:Plan/p1",
                Some("an older sentence that was removed"),
                "Is this still true?",
            ),
            // No block at all.
            note(
                "h2:Gone/p9",
                Some("a block of an older file"),
                "Where did it go?",
            ),
        ]),
    );
    assert_fake_terminal_first("review-notes.html", &file);
    assert_no_picture_script("review-notes.html", &file);
    assert!(file.contains(&format!("data-timeout=\"{TIMEOUT_SECS}\"")));
    assert_eq!(
        file.matches("<aside class=\"earlier\">").count(),
        2,
        "{file}"
    );
    assert!(file.contains("Who switches it?"));
    assert_eq!(file.matches("text changed").count(), 1);
    assert!(file.contains("Is this still true?"));
    assert!(file.contains("Earlier notes without a matching block"));
    assert!(file.contains("Where did it go?"));
}

/// A small script at the end of `review-diagram.html`. It queues a note on a node and on an edge,
/// so the picture shows their dots, and it opens the card of a second node.
const DIAGRAM_SCRIPT: &str = "<script>\n\
/* picture: diagram */\n\
(function () {\n\
  var $ = function (id) { return document.getElementById(id); };\n\
  var at = function (a) { return document.querySelector('[data-at=\"' + a + '\"]'); };\n\
  var type = function (text) {\n\
    $('card-note').value = text;\n\
    $('card-note').dispatchEvent(new Event('input', { bubbles: true }));\n\
  };\n\
  var up = function (el) { el.dispatchEvent(new MouseEvent('mouseup', { bubbles: true })); };\n\
  var step = [\n\
    function () { up(at('h2:Flow/diagram1/node:Review')); },\n\
    function () { type('Who reviews the plan?'); $('card-add').click(); },\n\
    function () { up(at('h2:Flow/diagram1/edge:Review->Fix')); },\n\
    function () { type('Are all notes fixed?'); $('card-add').click(); },\n\
    function () { up(at('h2:Flow/diagram1/node:Fix')); },\n\
    function () { type('Fix in place, or in a new plan?'); window.scrollTo(0, 0); }\n\
  ];\n\
  step.forEach(function (fn, i) { setTimeout(fn, 400 * (i + 1)); });\n\
})();\n\
</script>\n";

#[test]
fn review_diagram_page_has_dots_and_earlier_notes() {
    let doc = markdown::render(&fixture("live-diagram-notes.md"));
    let placed = place(
        &doc,
        vec![
            note(
                "h2:Flow/diagram1/node:Draft",
                Some("Write plan"),
                "Who writes it?",
            ),
            note(
                "h2:Flow/diagram1/node:Fix",
                Some("Fix the plan"),
                "Fix what?",
            ),
        ],
    );
    let html = review::render("Plan", &doc, &placed, TIMEOUT_SECS, IDLE_SECS, None);
    let html = html.replacen("</body>", &format!("{DIAGRAM_SCRIPT}</body>"), 1);
    let file = write_page("review-diagram.html", &html);
    assert_fake_terminal_first("review-diagram.html", &file);
    for address in [
        "h2:Flow/diagram1",
        "h2:Flow/diagram1/node:Review",
        "h2:Flow/diagram1/edge:Review-&gt;Fix",
    ] {
        assert!(
            file.contains(&format!("data-at=\"{address}\"")),
            "{address}"
        );
    }
    assert_eq!(file.matches("<aside class=\"earlier\">").count(), 2);
    assert_eq!(file.matches("text changed").count(), 1);
}

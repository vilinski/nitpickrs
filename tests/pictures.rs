//! Writes the pages of `ask` and `review` to `target/pages/`, with a fake terminal.
//!
//! The check role of hansolo opens these files in a browser without a window and adds pictures
//! to its report. A page needs `window.agterm` to start: without it the page shows the error
//! "No terminal host found". The fake terminal comes first in `<head>`, because
//! `assets/bridge.js` reads `window.agterm` once at its start.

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

fn review_page(notes: Vec<Note>) -> String {
    let doc = markdown::render(&fixture("review.md"));
    let placed = place(&doc, notes);
    review::render("Plan", &doc, &placed, TIMEOUT_SECS, IDLE_SECS)
}

#[test]
fn ask_page_has_the_fake_terminal() {
    let q = question::parse(&fixture("ask.md")).expect("parse ask.md");
    let file = write_page("ask.html", &page::render(&q));
    assert_fake_terminal_first("ask.html", &file);
    assert!(file.contains("type=\"radio\""));
    assert!(file.contains("Recommended"));
}

#[test]
fn review_page_has_the_fake_terminal() {
    let file = write_page("review.html", &review_page(vec![]));
    assert_fake_terminal_first("review.html", &file);
    assert!(file.contains(&format!("data-timeout=\"{TIMEOUT_SECS}\"")));
    assert!(file.contains("<div id=\"doc\">"));
    assert!(file.contains("Overview of the plan"));
    assert!(!file.contains("class=\"earlier\""));
    assert!(!file.contains("text changed"));
    assert!(!file.contains("Earlier notes without a matching block"));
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

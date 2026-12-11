//! Tests of the `review` page.
//!
//! The behaviour of the page script runs in `review_harness.js` (needs Node.js: without it
//! that test is skipped). The markup is checked here.

use std::path::PathBuf;
use std::process::Command;

use nitpickrs::answer::Note;
use nitpickrs::earlier::{Placed, place};
use nitpickrs::markdown::{self, Document};
use nitpickrs::review::render;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn page_script_collects_and_sends_the_notes() {
    let out = match Command::new("node")
        .arg(root().join("tests/review_harness.js"))
        .arg(root().join("assets/bridge.js"))
        .arg(root().join("assets/review.js"))
        .output()
    {
        Ok(out) => out,
        Err(e) => {
            eprintln!("skipped: node is not available ({e})");
            return;
        }
    };
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

const SRC: &str = "## A\n\npara one\n\n- item one\n- item two\n\n| H |\n|---|\n| c1 |\n| c2 |\n";

fn note(at: &str, quote: Option<&str>, text: &str) -> Note {
    Note {
        at: at.into(),
        quote: quote.map(Into::into),
        note: text.into(),
    }
}

fn page(notes: Vec<Note>) -> String {
    let doc = markdown::render(SRC);
    let placed = place(&doc, notes);
    render("Plan", &doc, &placed, 90, 240)
}

fn aside(quote: &str, text: &str) -> String {
    format!(
        "<aside class=\"earlier\"><span class=\"q\">{quote}</span><span class=\"n\">{text}</span></aside>"
    )
}

#[test]
fn page_has_the_card_the_queue_and_the_send_button() {
    let html = page(vec![]);
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("<main id=\"review\" data-timeout=\"90\" data-idle=\"240\">"));
    assert!(html.contains("<div id=\"doc\">"));
    assert!(html.contains("<div id=\"card\" hidden>"));
    assert!(html.contains("<div id=\"card-quote\"></div>"));
    assert!(html.contains("<textarea id=\"card-note\""));
    assert!(html.contains("id=\"card-add\" type=\"button\">Add note</button>"));
    assert!(html.contains("id=\"card-cancel\" type=\"button\">Cancel</button>"));
    assert!(html.contains("<div id=\"bar\">"));
    assert!(html.contains("<ul id=\"queue\""));
    assert!(html.contains("<div id=\"confirm\" hidden></div>"));
    assert!(html.contains("id=\"send\" type=\"button\">Send without notes</button>"));
    assert!(html.contains("<div id=\"err\" role=\"alert\"></div>"));
    assert!(html.contains("<p data-at=\"h2:A/p1\""));
    assert!(!html.contains("class=\"earlier\""), "no earlier notes");
    assert!(!html.contains("Earlier notes without a matching block"));
    // The scripts: the bridge comes before the page script.
    let bridge = html.find("const nitpick").expect("bridge");
    let review = html.find("const notes = []").expect("review script");
    assert!(bridge < review);
    // The marker class of the script has a rule in the style.
    assert!(html.contains("[data-at].noted{"));
}

#[test]
fn data_timeout_and_data_idle_are_the_times() {
    let doc = markdown::render(SRC);
    let html = render("Plan", &doc, &[], 7, 3);
    assert!(html.contains("<main id=\"review\" data-timeout=\"7\" data-idle=\"3\">"));
}

#[test]
fn an_earlier_note_follows_its_paragraph() {
    let html = page(vec![note("h2:A/p1", Some("para one"), "why?")]);
    let expected = format!("para one</p>{}", aside("para one", "why?"));
    assert!(html.contains(&expected), "{html}");
}

#[test]
fn an_earlier_note_of_a_list_item_is_inside_the_item() {
    let html = page(vec![note("h2:A/li1", Some("item one"), "and this?")]);
    let expected = format!("item one{}</li>", aside("item one", "and this?"));
    assert!(html.contains(&expected), "{html}");
}

#[test]
fn an_earlier_note_of_a_table_row_follows_the_table() {
    let html = page(vec![note("h2:A/tr2", Some("c1"), "check")]);
    let expected = format!("</table></div>{}", aside("c1", "check"));
    assert!(html.contains(&expected), "{html}");
}

#[test]
fn notes_are_ordered_by_position_and_keep_their_order_at_one_place() {
    let html = page(vec![
        note("h2:A/tr3", Some("c2"), "third"),
        note("h2:A/p1", Some("para one"), "first"),
        note("h2:A/tr2", Some("c1"), "second"),
    ]);
    let pos = |text: &str| {
        html.find(&format!("<span class=\"n\">{text}</span>"))
            .expect(text)
    };
    assert!(pos("first") < pos("third"));
    assert!(
        pos("third") < pos("second"),
        "the order of the notes at the table"
    );
    assert_eq!(html.matches("class=\"earlier\"").count(), 3);
    assert!(html.contains("c2</td></tr></tbody></table></div><aside"));
}

#[test]
fn the_badge_shows_only_for_a_changed_block() {
    let html = page(vec![note("h2:A/p1", Some("a gone phrase"), "was here")]);
    assert!(html.contains("<aside class=\"earlier\"><span class=\"badge\">text changed</span>"));
    assert!(html.contains("<span class=\"q\">a gone phrase</span>"));
    let html = page(vec![note("h2:A/p1", Some("para one"), "fine")]);
    assert!(!html.contains("text changed"));
}

#[test]
fn a_note_without_a_block_goes_to_the_list_at_the_top() {
    let html = page(vec![
        note("h2:Gone/p9", Some("lost <b>text</b>"), "where is it?"),
        note("h2:A/p1", Some("para one"), "placed"),
    ]);
    let list = html
        .find("Earlier notes without a matching block")
        .expect("heading");
    assert!(list < html.find("<div id=\"doc\">").expect("doc"));
    assert!(html.contains("<span class=\"at\">h2:Gone/p9</span>"));
    assert!(html.contains("<span class=\"q\">lost &lt;b&gt;text&lt;/b&gt;</span>"));
    assert!(html.contains("<span class=\"n\">where is it?</span>"));
    assert_eq!(
        html.matches("where is it?").count(),
        1,
        "not in the document too"
    );
    assert_eq!(
        html.matches("class=\"earlier\"").count(),
        1,
        "the placed note only"
    );
}

#[test]
fn a_note_without_a_quote_shows_only_the_note() {
    let html = page(vec![note("h2:A/p1", None, "no quote")]);
    assert!(html.contains("<aside class=\"earlier\"><span class=\"n\">no quote</span></aside>"));
}

#[test]
fn title_and_notes_are_escaped() {
    let doc = markdown::render(SRC);
    let evil = "<img src=x onerror=alert(1)>\"&'";
    let mut placed = place(&doc, vec![note("h2:A/p1", Some("para one"), evil)]);
    placed.push(Placed {
        note: note(evil, Some(evil), evil),
        block: None,
        changed: false,
    });
    let html = render("<script>alert(1)</script>", &doc, &placed, 90, 240);
    assert!(html.contains("<title>&lt;script&gt;alert(1)&lt;/script&gt;</title>"));
    assert!(!html.contains("<img"));
    assert!(!html.contains("<script>alert"));
    let escaped = "&lt;img src=x onerror=alert(1)&gt;&quot;&amp;&#39;";
    assert!(html.contains(&format!("<span class=\"n\">{escaped}</span>")));
    assert!(html.contains(&format!("<span class=\"at\">{escaped}</span>")));
}

#[test]
fn a_note_with_an_unknown_block_index_goes_to_the_list() {
    let doc = Document {
        html: "<p data-at=\"p1\">x</p>".into(),
        blocks: vec![],
    };
    let placed = [Placed {
        note: note("p1", None, "n"),
        block: Some(3),
        changed: false,
    }];
    let html = render("T", &doc, &placed, 5, 3);
    assert!(html.contains("Earlier notes without a matching block"));
}

#[test]
fn styles_and_scripts_stay_small() {
    let size: usize = ["page.css", "review.css", "bridge.js", "review.js"]
        .iter()
        .map(|f| std::fs::read(root().join("assets").join(f)).expect(f).len())
        .sum();
    assert!(
        size <= 20_000,
        "page.css, review.css, bridge.js and review.js: {size} bytes"
    );
}

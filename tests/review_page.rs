//! Tests of the `review` page.
//!
//! The page script runs in `review_harness.js`. It needs Node.js in PATH: the test fails
//! without it. The markup is checked here.

mod common;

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
    let out = Command::new("node")
        .arg(root().join("tests/review_harness.js"))
        .arg(root().join("assets/bridge.js"))
        .arg(root().join("assets/review.js"))
        .arg(root().join("assets/page.js"))
        .output()
        .unwrap_or_else(|e| {
            panic!(
                "Node.js not found: cannot start `node` ({e}); \
                 the review page checks need it in PATH"
            )
        });
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn page_script_test_fails_without_node() {
    common::assert_fails_without_node("page_script_collects_and_sends_the_notes");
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
    render("Plan", &doc, &placed, 90, 240, None)
}

/// The header of an earlier note: the name of the section, the tag, `Previous run · read-only`.
fn header(name: &str, tag: &str) -> String {
    let tag = if tag.is_empty() {
        String::new()
    } else {
        format!("<span class=\"tag\">{tag}</span>")
    };
    let name = if name.is_empty() && tag.is_empty() {
        String::new()
    } else {
        format!("<span class=\"et\">{name}{tag}</span>")
    };
    format!("<div class=\"eh\">{name}<span class=\"em\">Previous run · read-only</span></div>")
}

/// An earlier note in the section `A` of `SRC`, without the tag.
fn aside(quote: &str, text: &str) -> String {
    format!(
        "<aside class=\"earlier\">{}<span class=\"q\">{quote}</span><span class=\"n\">{text}</span></aside>",
        header("A", "")
    )
}

#[test]
fn page_has_the_card_the_queue_and_the_send_button() {
    let html = page(vec![]);
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("<main id=\"review\" data-timeout=\"90\" data-idle=\"240\">"));
    assert!(html.contains("<div id=\"doc\">"));
    assert!(html.contains("<div id=\"card\" hidden>"));
    assert!(html.contains("<span id=\"card-at\"></span><span id=\"card-quote\"></span>"));
    assert!(html.contains("<textarea id=\"card-note\""));
    assert!(html.contains("<span class=\"hint\">⌘↵ to add</span>"));
    // The order of the design: Cancel, then Add note.
    assert!(html.contains(
        "<button id=\"card-cancel\" type=\"button\">Cancel</button>\
         <button id=\"card-add\" type=\"button\">Add note</button>"
    ));
    assert!(html.contains("<div id=\"bar\">"));
    assert!(html.contains("<ul id=\"queue\""));
    // The footer: the status of the page on the left, Send on the right.
    assert!(html.contains(
        "<div class=\"st\"><div id=\"confirm\" hidden></div><div id=\"err\" role=\"alert\"></div></div>\
         <button id=\"send\" type=\"button\">Send without notes</button>"
    ));
    assert!(html.contains("<p data-at=\"h2:A/p1\""));
    assert!(!html.contains("class=\"earlier\""), "no earlier notes");
    assert!(!html.contains("Earlier notes without a matching block"));
    // The scripts: the bridge comes before the page script.
    let bridge = html.find("const nitpick").expect("bridge");
    let review = html.find("const notes = []").expect("review script");
    assert!(bridge < review);
    // The marker class of the script has a rule in the style: the line of the section.
    assert!(html.contains(".block:has(.noted)::before{"));
    assert!(html.contains(".block:has(.noted) .block-marker{"));
    assert!(
        !html.contains("[data-at].noted"),
        "no outline of a block any more"
    );
}

#[test]
fn the_top_bar_has_the_title_the_number_of_notes_and_the_time() {
    let doc = markdown::render(SRC);
    let html = render("Plan <b>&\"x\"", &doc, &[], 90, 240, None);
    let bar = html.find("<header class=\"top-bar\">").expect("top bar");
    let end = html.find("</header>").expect("end of the top bar");
    let top = &html[bar..end];
    assert!(top.contains("<use href=\"#i-file\"/>"));
    assert!(top.contains("<span class=\"tt\">Plan &lt;b&gt;&amp;&quot;x&quot;</span>"));
    assert!(top.contains("<span id=\"note-count\">0 notes</span>"));
    // The time is hidden until the script starts the clock: no terminal, no time.
    // A click on the time pauses it, so it is a button.
    assert!(top.contains("<button type=\"button\" id=\"countdown\""));
    assert!(top.contains(" hidden><svg aria-hidden=\"true\"><use href=\"#i-clock\"/>"));
    assert!(top.contains("<use href=\"#i-clock\"/>"));
    assert!(top.contains("<span id=\"countdown-text\"></span>"));
    // The slot of the theme menu is the last item on the right. The bridge fills it.
    assert!(top.ends_with("<span id=\"theme\"></span></span>"));
    // The line of the pause is under the bar.
    assert!(html[end..].starts_with(
        "</header>\n<div id=\"paused\" hidden>Paused. Click the time to continue.</div>"
    ));
    let head = &html[..html.find("</head>").expect("end of head")];
    assert!(
        head.contains("const nitpick"),
        "the bridge runs in the head"
    );
    assert!(
        html.find("<div id=\"doc\">").expect("doc") > end,
        "the bar comes first"
    );
    assert!(!html.contains("<b>&"), "the title is escaped");
}

#[test]
fn the_icons_are_symbols_of_the_page() {
    let html = page(vec![]);
    for id in [
        "dots", "file", "clock", "pause", "quote", "note", "edit", "remove",
    ] {
        assert_eq!(
            html.matches(&format!("<symbol id=\"i-{id}\" viewBox=\"0 0 24 24\""))
                .count(),
            1,
            "symbol {id}"
        );
    }
    // The symbols carry the stroke and the fill.
    assert_eq!(html.matches("stroke=\"currentColor\"").count(), 7);
    assert!(html.contains("<symbol id=\"i-dots\" viewBox=\"0 0 24 24\" fill=\"currentColor\">"));
    // The marker button of the first section uses a symbol.
    assert!(html.contains("<use href=\"#i-dots\"/>"));
}

#[test]
fn the_page_has_no_style_of_the_ask_page_and_no_external_resource() {
    let html = page(vec![note("h2:A/p1", Some("para one"), "x")]);
    // The page follows the system theme like ask, but has no style of the ask page.
    assert!(html.contains("[data-theme=light]{color-scheme:light}"));
    assert!(html.contains("color-scheme:light dark"));
    assert!(!html.contains("--card"));
    assert_eq!(html.matches("<style>").count(), 1);
    assert_eq!(
        html.matches("<script>").count(),
        2,
        "the bridge and the page"
    );
    for needle in [
        "http://", "https://", "src=", "url(", "@import", "<link", "<iframe",
    ] {
        assert!(!html.contains(needle), "{needle}");
    }
    // Neither of the styles of the design that the page leaves out.
    for needle in [
        "Queued for next agent run",
        "agent-badge",
        "@keyframes",
        "transition:",
    ] {
        assert!(!html.contains(needle), "{needle}");
    }
}

#[test]
fn data_timeout_and_data_idle_are_the_times() {
    let doc = markdown::render(SRC);
    let html = render("Plan", &doc, &[], 7, 3, None);
    assert!(html.contains("<main id=\"review\" data-timeout=\"7\" data-idle=\"3\">"));
}

#[test]
fn data_kept_holds_the_escaped_notes_of_the_last_round() {
    let doc = markdown::render(SRC);
    let kept = r#"{"notes":[{"at":"h2:A/p1","note":"a <b> & \"c\""}],"draft":0}"#;
    let html = render("Plan", &doc, &[], 7, 3, Some(kept));
    assert!(html.contains(concat!(
        "<main id=\"review\" data-timeout=\"7\" data-idle=\"3\" data-kept=\"",
        "{&quot;notes&quot;:[{&quot;at&quot;:&quot;h2:A/p1&quot;,&quot;note&quot;:",
        "&quot;a &lt;b&gt; &amp; \\&quot;c\\&quot;&quot;}],&quot;draft&quot;:0}\">"
    )));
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
fn the_tag_shows_only_for_a_changed_block() {
    let html = page(vec![note("h2:A/p1", Some("a gone phrase"), "was here")]);
    let expected = format!(
        "<aside class=\"earlier\">{}<span class=\"q\">a gone phrase</span>",
        header("A", "text changed")
    );
    assert!(html.contains(&expected), "{html}");
    let html = page(vec![note("h2:A/p1", Some("para one"), "fine")]);
    assert!(!html.contains("text changed"));
}

#[test]
fn an_earlier_note_has_the_header_of_the_design() {
    let html = page(vec![note("h2:A/p1", Some("para one"), "why?")]);
    let expected = "<aside class=\"earlier\"><div class=\"eh\"><span class=\"et\">A</span>\
        <span class=\"em\">Previous run · read-only</span></div>";
    assert!(html.contains(expected), "{html}");
}

#[test]
fn the_quote_is_left_out_when_it_is_the_name_of_the_section() {
    let html = page(vec![note("h2:A", Some("A"), "about the heading")]);
    let expected = format!(
        "<aside class=\"earlier\">{}<span class=\"n\">about the heading</span></aside>",
        header("A", "")
    );
    assert!(html.contains(&expected), "{html}");
    assert!(!html.contains("<span class=\"q\">A</span>"));
}

#[test]
fn a_section_without_a_name_has_no_name_in_the_header() {
    let doc = markdown::render("para one\n\n## B\n\ntext\n");
    let placed = place(&doc, vec![note("p1", Some("para one"), "x")]);
    let html = render("Plan", &doc, &placed, 90, 240, None);
    let expected = format!(
        "<aside class=\"earlier\">{}<span class=\"q\">para one</span>",
        header("", "")
    );
    assert!(html.contains(&expected), "{html}");
    assert!(!html.contains("class=\"et\""));
    // A changed block without a name has the tag alone.
    let placed = place(&doc, vec![note("p1", Some("a gone phrase"), "x")]);
    let html = render("Plan", &doc, &placed, 90, 240, None);
    assert!(html.contains(&header("", "text changed")), "{html}");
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
    let expected = format!(
        "<aside class=\"earlier\">{}<span class=\"n\">no quote</span></aside>",
        header("A", "")
    );
    assert!(html.contains(&expected), "{html}");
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
    let html = render("<script>alert(1)</script>", &doc, &placed, 90, 240, None);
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
    let html = render("T", &doc, &placed, 5, 3, None);
    assert!(html.contains("Earlier notes without a matching block"));
}

#[test]
fn styles_and_scripts_stay_small() {
    // Each asset counts, also a new one. Only `page.css` and `page.js` belong to the
    // page of `ask` alone, so they are not in the sum.
    let mut names = Vec::new();
    let mut size = 0;
    for entry in std::fs::read_dir(root().join("assets")).expect("assets") {
        let path = entry.expect("asset").path();
        let name = path
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        if name == "page.css" || name == "page.js" {
            continue;
        }
        size += std::fs::read(&path).expect("read asset").len();
        names.push(name);
    }
    names.sort();
    assert!(
        names.iter().any(|n| n == "review.js"),
        "the review assets are in the sum: {names:?}"
    );
    // Raised from 23 000 for the light and the dark color theme, and from 23 500 to 24 500
    // for the HTTP bridge.
    assert!(size <= 24_500, "{names:?}: {size} bytes");
}

#[test]
fn chip_click_never_adds_or_resets_time() {
    scenario::run("a click on the chip");
}

#[test]
fn pause_stops_the_time_and_shows_the_paused_line() {
    scenario::run("a pause stops|after the resume|while paused");
}

#[test]
fn a_change_restarts_the_time() {
    scenario::run("each change starts|the hard limit");
}

#[path = "common/scenario.rs"]
mod scenario;

#[test]
fn a_whole_diagram_note_opens_for_timeline_and_gantt() {
    scenario::run("schedule block");
}
#[test]
fn a_click_on_a_gantt_task_and_a_timeline_period_opens_a_note_with_a_dot() {
    scenario::run("schedule node");
}

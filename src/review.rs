//! Renders the `review` page: the document, the notes of an earlier run, the note card and the queue.
//!
//! The page script (`assets/review.js`) opens the card, collects the notes and sends them.
//! This file builds the static markup. Everything that comes from the file or from the notes
//! is escaped.

use std::fmt::Write as _;

use crate::answer::Note;
use crate::earlier::Placed;
use crate::markdown::Document;
use crate::page::{document, escape};

const PAGE_CSS: &str = include_str!("../assets/page.css");
const CSS: &str = include_str!("../assets/review.css");
const BRIDGE_JS: &str = include_str!("../assets/bridge.js");
const JS: &str = include_str!("../assets/review.js");

// `write!` to a `String` cannot fail, so its result is dropped in this file.
fn earlier_note(out: &mut String, p: &Placed) {
    out.push_str("<aside class=\"earlier\">");
    if p.changed {
        out.push_str("<span class=\"badge\">text changed</span>");
    }
    write_note(out, &p.note);
    out.push_str("</aside>");
}

fn write_note(out: &mut String, n: &Note) {
    if let Some(q) = n.quote.as_deref().filter(|q| !q.trim().is_empty()) {
        let _ = write!(out, "<span class=\"q\">{}</span>", escape(q));
    }
    let _ = write!(out, "<span class=\"n\">{}</span>", escape(&n.note));
}

/// The notes without a block, as a list at the top of the page.
fn orphans(out: &mut String, doc: &Document, earlier: &[Placed]) {
    let lost: Vec<&Placed> = earlier
        .iter()
        .filter(|p| p.block.is_none_or(|i| i >= doc.blocks.len()))
        .collect();
    if lost.is_empty() {
        return;
    }
    out.push_str("<section id=\"orphans\"><h2>Earlier notes without a matching block</h2><ul>\n");
    for p in lost {
        let _ = write!(out, "<li><span class=\"at\">{}</span> ", escape(&p.note.at));
        write_note(out, &p.note);
        out.push_str("</li>\n");
    }
    out.push_str("</ul></section>\n");
}

/// The HTML of the document with the earlier notes at their blocks.
fn body(doc: &Document, earlier: &[Placed]) -> String {
    // Stable sort: the notes at one offset keep their order.
    let mut at: Vec<(usize, &Placed)> = earlier
        .iter()
        .filter_map(|p| Some((doc.blocks.get(p.block?)?.notes_at, p)))
        .collect();
    at.sort_by_key(|(offset, _)| *offset);
    let mut out = String::with_capacity(doc.html.len());
    let mut done = 0;
    for (offset, p) in at {
        out.push_str(doc.html.get(done..offset).unwrap_or_default());
        done = offset;
        earlier_note(&mut out, p);
    }
    out.push_str(doc.html.get(done..).unwrap_or_default());
    out
}

/// Renders the page of one review run.
///
/// `earlier` holds the notes of an earlier run, placed in `doc` (see [`crate::earlier::place`]).
/// `timeout_secs` goes to the page as `data-timeout`: the page sends its notes itself 10 seconds
/// before the deadline. `idle_secs` goes to the page as `data-idle`: after that time without
/// activity the page sends its notes, also an empty list.
#[must_use]
pub fn render(
    title: &str,
    doc: &Document,
    earlier: &[Placed],
    timeout_secs: u64,
    idle_secs: u64,
) -> String {
    let mut main =
        format!("<main id=\"review\" data-timeout=\"{timeout_secs}\" data-idle=\"{idle_secs}\">\n");
    orphans(&mut main, doc, earlier);
    let _ = writeln!(main, "<div id=\"doc\">{}</div>", body(doc, earlier));
    main.push_str(concat!(
        "<div id=\"card\" hidden>",
        "<div id=\"card-quote\"></div>",
        "<textarea id=\"card-note\" rows=\"3\" aria-label=\"Note\"></textarea>",
        "<div class=\"row\">",
        "<button id=\"card-add\" type=\"button\">Add note</button>",
        "<button id=\"card-cancel\" type=\"button\">Cancel</button>",
        "</div></div>\n",
        "<div id=\"bar\">",
        "<ul id=\"queue\" aria-label=\"Queued notes\"></ul>",
        "<div id=\"confirm\" hidden></div>",
        "<button id=\"send\" type=\"button\">Send without notes</button>",
        "<div id=\"err\" role=\"alert\"></div>",
        "</div>\n</main>\n",
    ));
    document(title, &[PAGE_CSS, CSS], &main, &[BRIDGE_JS, JS])
}

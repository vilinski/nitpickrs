//! Renders the `review` page: the top bar, the document, the notes of an earlier run, the note
//! card and the queue.
//!
//! The page script (`assets/review.js`) opens the card, collects the notes and sends them.
//! This file builds the static markup. Everything that comes from the file or from the notes
//! is escaped.

use std::fmt::Write as _;

use crate::answer::Note;
use crate::earlier::Placed;
use crate::markdown::Document;
use crate::page::{PAUSED, TIME, TIME_ICONS, document, escape};

const CSS: &str = include_str!("../assets/review.css");
const JS: &str = include_str!("../assets/review.js");

/// The icons of the page, used as `<svg><use href="#i-..."/></svg>`. The symbols carry the
/// stroke and fill, so a use needs no attributes. The box takes no room.
const ICONS: &str = concat!(
    "<svg style=\"position:absolute;width:0;height:0\" aria-hidden=\"true\">",
    "<symbol id=\"i-dots\" viewBox=\"0 0 24 24\" fill=\"currentColor\">",
    "<circle cx=\"6\" cy=\"12\" r=\"1.8\"/><circle cx=\"12\" cy=\"12\" r=\"1.8\"/>",
    "<circle cx=\"18\" cy=\"12\" r=\"1.8\"/></symbol>",
    "<symbol id=\"i-file\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" ",
    "stroke-width=\"1.75\" stroke-linecap=\"round\" stroke-linejoin=\"round\">",
    "<path d=\"M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z\"/>",
    "<polyline points=\"14 2 14 8 20 8\"/><polyline points=\"9 15 11 17 15 13\"/></symbol>",
    "<symbol id=\"i-quote\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" ",
    "stroke-width=\"1.75\" stroke-linecap=\"round\" stroke-linejoin=\"round\">",
    "<path d=\"M10 11H6a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v6c0 2-1 3-3 4\"/>",
    "<path d=\"M19 11h-4a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v6c0 2-1 3-3 4\"/></symbol>",
    "<symbol id=\"i-note\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" ",
    "stroke-width=\"1.75\" stroke-linecap=\"round\" stroke-linejoin=\"round\">",
    "<rect x=\"3\" y=\"3\" width=\"18\" height=\"18\" rx=\"3\"/>",
    "<line x1=\"12\" y1=\"8\" x2=\"12\" y2=\"12\"/>",
    "<circle cx=\"12\" cy=\"16\" r=\"0.6\" fill=\"currentColor\"/></symbol>",
    "<symbol id=\"i-edit\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" ",
    "stroke-width=\"1.75\" stroke-linecap=\"round\" stroke-linejoin=\"round\">",
    "<path d=\"M12 20h9\"/><path d=\"M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z\"/></symbol>",
    "<symbol id=\"i-remove\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" ",
    "stroke-width=\"1.75\" stroke-linecap=\"round\" stroke-linejoin=\"round\">",
    "<line x1=\"18\" y1=\"6\" x2=\"6\" y2=\"18\"/><line x1=\"6\" y1=\"6\" x2=\"18\" y2=\"18\"/></symbol>",
    "</svg>\n",
);

// `write!` to a `String` cannot fail, so its result is dropped in this file.

/// An earlier note of a block: the header of the design, then the quote and the note.
/// `section` is the name of the section of the block, empty when it has none.
fn earlier_note(out: &mut String, p: &Placed, section: &str) {
    out.push_str("<aside class=\"earlier\"><div class=\"eh\">");
    if !section.is_empty() || p.changed {
        let _ = write!(out, "<span class=\"et\">{}", escape(section));
        if p.changed {
            out.push_str("<span class=\"tag\">text changed</span>");
        }
        out.push_str("</span>");
    }
    out.push_str("<span class=\"em\">Previous run · read-only</span></div>");
    write_note(out, &p.note, section);
    out.push_str("</aside>");
}

/// The quote (left out when it is blank or equals `section`) and the note.
fn write_note(out: &mut String, n: &Note, section: &str) {
    let quote = n.quote.as_deref().map(str::trim);
    if let Some(q) = quote.filter(|q| !q.is_empty() && *q != section) {
        let _ = write!(out, "<span class=\"q\">{}</span>", escape(q));
    }
    let _ = write!(out, "<span class=\"n\">{}</span>", escape(&n.note));
}

/// The notes without a block, as a read-only card at the top of the page.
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
        write_note(out, &p.note, "");
        out.push_str("</li>\n");
    }
    out.push_str("</ul></section>\n");
}

/// The HTML of the document with the earlier notes at their blocks.
fn body(doc: &Document, earlier: &[Placed]) -> String {
    // Stable sort: the notes at one offset keep their order.
    let mut at: Vec<(usize, &Placed, &str)> = earlier
        .iter()
        .filter_map(|p| {
            let block = doc.blocks.get(p.block?)?;
            Some((block.notes_at, p, block.section.as_str()))
        })
        .collect();
    at.sort_by_key(|(offset, ..)| *offset);
    let mut out = String::with_capacity(doc.html.len());
    let mut done = 0;
    for (offset, p, section) in at {
        out.push_str(doc.html.get(done..offset).unwrap_or_default());
        done = offset;
        earlier_note(&mut out, p, section);
    }
    out.push_str(doc.html.get(done..).unwrap_or_default());
    out
}

/// Renders the page of one review run.
///
/// `earlier` holds the notes of an earlier run, placed in `doc` (see [`crate::earlier::place`]).
/// `timeout_secs` goes to the page as `data-timeout`: the page reserves up to 10 seconds for submission and starts
/// again after each change. A click on the time pauses the count. `idle_secs` goes to the page as
/// `data-idle`: after that time without activity the page sends its notes, also an empty list.
/// `kept` is the JSON of the notes of the last round (`{"notes":[...],"draft":i}`). The page
/// opens the note at `draft`. For an edit, `previous` holds the text to restore on Cancel.
#[must_use]
pub fn render(
    title: &str,
    doc: &Document,
    earlier: &[Placed],
    timeout_secs: u64,
    idle_secs: u64,
    kept: Option<&str>,
) -> String {
    let mut main =
        format!("<main id=\"review\" data-timeout=\"{timeout_secs}\" data-idle=\"{idle_secs}\"");
    if let Some(k) = kept {
        let _ = write!(main, " data-kept=\"{}\"", escape(k));
    }
    main.push_str(">\n");
    main.push_str(ICONS);
    main.push_str(TIME_ICONS);
    let _ = writeln!(
        main,
        concat!(
            "<header class=\"top-bar\"><span class=\"tl\">",
            "<svg aria-hidden=\"true\"><use href=\"#i-file\"/></svg>",
            "<span class=\"tt\">{}</span></span><span class=\"tr\">",
            "<span id=\"note-count\">0 notes</span>{}",
            "<span id=\"theme\"></span></span></header>\n{}"
        ),
        escape(title),
        TIME,
        PAUSED.trim_end()
    );
    orphans(&mut main, doc, earlier);
    let _ = writeln!(main, "<div id=\"doc\">{}</div>", body(doc, earlier));
    main.push_str(concat!(
        "<div id=\"card\" hidden>",
        "<div class=\"ch\"><span id=\"card-at\"></span><span id=\"card-quote\"></span></div>",
        "<textarea id=\"card-note\" aria-label=\"Note\"></textarea>",
        "<div class=\"ca\"><span class=\"hint\">⌘↵ to add</span><span class=\"bg\">",
        "<button id=\"card-cancel\" type=\"button\">Cancel</button>",
        "<button id=\"card-add\" type=\"button\">Add note</button>",
        "</span></div></div>\n",
        "<div id=\"bar\">",
        "<ul id=\"queue\" aria-label=\"Queued notes\"></ul>",
        "<div class=\"bf\"><div class=\"st\">",
        "<div id=\"confirm\" hidden></div>",
        "<div id=\"err\" role=\"alert\"></div></div>",
        "<button id=\"send\" type=\"button\">Send without notes</button>",
        "</div></div>\n</main>\n",
    ));
    // `review.css` comes after the theme, so its colors replace the base colors of the theme.
    document(title, CSS, &main, JS)
}

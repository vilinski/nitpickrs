//! The second pass of the renderer: writes the HTML and sets the positions for the notes.
//!
//! The attributes of a block are known only at its end, so the first pass collects [`Op`]s.

use std::fmt::Write as _;

use super::{Block, Document, QUOTE_CHARS};
use crate::page::escape;

/// A part of the output.
pub(super) enum Op {
    /// Markup that is complete.
    Html(String),
    /// The opening tag of a block, with the attributes of the block.
    Open {
        idx: usize,
        tag: String,
        class: Option<&'static str>,
    },
    /// The opening tag of a section and its marker button. `heading` is the block of the
    /// heading that starts it, or `None` before the first heading.
    Section { heading: Option<usize> },
    /// The position for the notes of a block is here.
    Notes(usize),
}

/// Each whitespace run is one space, and the text is trimmed.
pub(crate) fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Builds the document. `raw` has the address and the raw text of each block.
/// Without `notes` the HTML has no marker button, no address and no `tabindex`.
pub(super) fn build(
    ops: Vec<Op>,
    raw: &[(String, String, Option<usize>)],
    notes: bool,
) -> Document {
    let mut blocks: Vec<Block> = raw
        .iter()
        .map(|(at, text, heading)| Block {
            at: at.clone(),
            text: collapse(text),
            notes_at: 0,
            section: heading.map_or_default(|h| collapse(&raw[h].1)),
        })
        .collect();
    let mut html = String::new();
    for op in ops {
        match op {
            Op::Html(s) => html.push_str(&s),
            Op::Notes(idx) => blocks[idx].notes_at = html.len(),
            Op::Section { .. } if !notes => html.push_str("<section class=\"block\">"),
            Op::Section { heading } => {
                let name = heading.map_or(String::new(), |h| blocks[h].text.clone());
                section_open(&mut html, &name);
            }
            Op::Open { idx, tag, class } => {
                let block = &blocks[idx];
                let _ = write!(html, "<{tag}");
                if let Some(class) = class {
                    let _ = write!(html, " class=\"{class}\"");
                }
                if !notes {
                    html.push('>');
                    continue;
                }
                let _ = write!(html, " data-at=\"{}\"", escape(&block.at));
                let quote: String = block.text.chars().take(QUOTE_CHARS).collect();
                let quote = quote.trim_end();
                if !quote.is_empty() {
                    let _ = write!(html, " data-q=\"{}\"", escape(quote));
                }
                html.push_str(" tabindex=\"0\">");
            }
        }
    }
    Document { html, blocks }
}

/// Writes the opening tag of a section and its marker button.
fn section_open(html: &mut String, name: &str) {
    let (attr, label) = if name.is_empty() {
        (String::new(), "Add note".to_owned())
    } else {
        let name = escape(name);
        (
            format!(" data-name=\"{name}\""),
            format!("Add note to {name}"),
        )
    };
    let _ = write!(
        html,
        "<section class=\"block\"{attr}><button class=\"block-marker\" type=\"button\" \
         tabindex=\"-1\" aria-label=\"{label}\"><svg aria-hidden=\"true\">\
         <use href=\"#i-dots\"/></svg></button>"
    );
}

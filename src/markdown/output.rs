//! The second pass of the renderer: writes the HTML.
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
}

/// Each whitespace run is one space, and the text is trimmed.
pub(crate) fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Without `notes` the HTML has no marker button, no address and no `tabindex`.
pub(super) fn build(ops: Vec<Op>, mut blocks: Vec<Block>, notes: bool) -> Document {
    for block in &mut blocks {
        block.text = collapse(&block.text);
    }
    let mut html = String::new();
    for op in ops {
        match op {
            Op::Html(s) => html.push_str(&s),
            Op::Section { .. } if !notes => html.push_str("<section class=\"block\">"),
            Op::Section { heading } => {
                let name = heading.map_or("", |h| blocks[h].text.as_str());
                section_open(&mut html, name);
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
                address(&mut html, &block.at, &block.text);
                html.push_str(" tabindex=\"0\">");
            }
        }
    }
    Document { html, blocks }
}

/// Writes the address and the quote of a block into its opening tag. `text` is collapsed.
pub(super) fn address(html: &mut String, at: &str, text: &str) {
    let _ = write!(html, " data-at=\"{}\"", escape(at));
    let quote: String = text.chars().take(QUOTE_CHARS).collect();
    let quote = quote.trim_end();
    if !quote.is_empty() {
        let _ = write!(html, " data-q=\"{}\"", escape(quote));
    }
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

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
    /// The position for the notes of a block is here.
    Notes(usize),
}

/// Each whitespace run is one space, and the text is trimmed.
pub(crate) fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Builds the document. `raw` has the address and the raw text of each block.
pub(super) fn build(ops: Vec<Op>, raw: &[(String, String)]) -> Document {
    let mut blocks: Vec<Block> = raw
        .iter()
        .map(|(at, text)| Block {
            at: at.clone(),
            text: collapse(text),
            notes_at: 0,
        })
        .collect();
    let mut html = String::new();
    for op in ops {
        match op {
            Op::Html(s) => html.push_str(&s),
            Op::Notes(idx) => blocks[idx].notes_at = html.len(),
            Op::Open { idx, tag, class } => {
                let block = &blocks[idx];
                let _ = write!(html, "<{tag}");
                if let Some(class) = class {
                    let _ = write!(html, " class=\"{class}\"");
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

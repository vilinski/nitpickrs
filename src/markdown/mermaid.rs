//! Mermaid blocks: a fenced `mermaid` block outside a block quote is a diagram block.
//!
//! The block has the kind `diagram`, for example `h2:Design/diagram1`.
//! When the diagram renders, the block is a `<div class="code-block diagram-block">` with the
//! cleaned SVG, and each node and edge is a block of its own below the address of the diagram.
//! The notes of all of them go after the diagram.
//! The text of the diagram block is its Mermaid source, so its `data-q` quotes the start of it.
//! When the diagram does not render, the block is a code block with line numbers and keeps
//! the address `diagram<n>`.

use super::Renderer;
use super::code::Code;
use super::output::Op;
use crate::diagram;

/// The state of the Mermaid blocks of a document.
#[derive(Debug, Default)]
pub(super) struct Mermaid {
    /// The source of the open Mermaid block, or `None` outside of one.
    source: Option<String>,
    /// The number of Mermaid blocks so far. The ids of the SVG get it as their prefix.
    count: usize,
    /// The nodes and edges get no address, because the page has no notes.
    without_notes: bool,
}

impl Mermaid {
    /// The state for a page without notes. `count` is the number of Mermaid blocks before.
    pub(super) fn without_notes(count: usize) -> Self {
        Self {
            source: None,
            count,
            without_notes: true,
        }
    }

    /// The number of Mermaid blocks so far.
    pub(super) const fn count(&self) -> usize {
        self.count
    }
}

/// Tells if the info string of a fenced code block names Mermaid.
pub(crate) fn is_mermaid(info: &str) -> bool {
    info.split_whitespace().next() == Some("mermaid")
}

impl Renderer {
    /// A Mermaid block is open.
    pub(super) fn in_mermaid(&self) -> bool {
        self.mermaid.source.is_some()
    }

    /// Starts a Mermaid block. Its text waits for the end of the block.
    pub(super) fn start_mermaid(&mut self) {
        self.mermaid.source = Some(String::new());
    }

    /// Adds source text to the open Mermaid block.
    pub(super) fn mermaid_text(&mut self, s: &str) {
        if let Some(source) = &mut self.mermaid.source {
            source.push_str(s);
        }
    }

    /// Ends the Mermaid block: writes the diagram, or a code block when it does not render.
    pub(super) fn end_mermaid(&mut self) {
        let source = self.mermaid.source.take().unwrap_or_default();
        self.mermaid.count += 1;
        let at = self.next_at("diagram");
        let rendered = if self.mermaid.without_notes {
            diagram::render_plain(&source, self.mermaid.count)
        } else {
            diagram::render(&source, &at, self.mermaid.count)
        };
        if let Ok(rendered) = rendered {
            self.new_block(at, "div", Some("code-block diagram-block"));
            // The source is the text of the block, as for a code block, so that a note on the
            // whole diagram quotes its start. The page does not show it.
            self.plain(&source);
            self.html("<span class=\"diagram-lang\">mermaid</span>");
            self.html(&rendered.svg);
            self.end_block("div");
            for item in rendered.items {
                let idx = self.blocks.len();
                self.blocks.push((item.at, item.text, self.heading));
                self.ops.push(Op::Notes(idx));
            }
        } else {
            self.new_block(at, "pre", None);
            self.html("<code>");
            self.code = Code::BetweenLines;
            self.code_text(&source);
            self.end_code();
            self.html("</code>");
            self.end_block("pre");
        }
        self.plain(" ");
    }
}

#[cfg(test)]
mod tests {
    use super::is_mermaid;
    use crate::markdown::render;

    #[test]
    fn the_first_word_names_mermaid() {
        assert!(is_mermaid("mermaid"));
        assert!(is_mermaid(" mermaid  title"));
        assert!(!is_mermaid("mermaidjs"));
        assert!(!is_mermaid(""));
        assert!(!is_mermaid("rust"));
    }

    #[test]
    fn the_diagram_block_quotes_the_start_of_its_source() {
        let doc = render("# Plan\n\n```mermaid\nflowchart LR\n  A[Start]   -->   B[End]\n```\n");
        let block = doc
            .blocks
            .iter()
            .find(|b| b.at == "h1:Plan/diagram1")
            .unwrap();
        assert!(block.text.starts_with("flowchart LR"), "{}", block.text);
        assert!(
            doc.html.contains(
                "<div class=\"code-block diagram-block\" data-at=\"h1:Plan/diagram1\" \
                 data-q=\"flowchart LR A[Start] --&gt; B[End]\" tabindex=\"0\">"
            ),
            "{}",
            doc.html
        );
        // The source is no visible text: the block has the label and the SVG only.
        assert!(!doc.html.contains(">flowchart LR"), "{}", doc.html);
    }
}

//! Code lines: each line of a code block or a metadata block is a `<span class="code-line">`.
//!
//! The line break stays inside the span, so a text selection over two lines still has it.
//! The numbers of the lines come from CSS, so they are not in the HTML.

use super::Renderer;

/// Where the renderer is in a code block.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Code {
    /// Not in a code block.
    #[default]
    Outside,
    /// In a code block, and no line is open.
    BetweenLines,
    /// In a code block, and a `code-line` span is open.
    InLine,
}

impl Renderer {
    /// Writes text of a code block. One event can hold several lines or a part of a line,
    /// so the state "a line is open" stays between the events.
    pub(super) fn code_text(&mut self, s: &str) {
        for part in s.split_inclusive('\n') {
            if self.code != Code::InLine {
                self.html("<span class=\"code-line\">");
            }
            self.text(part);
            if part.ends_with('\n') {
                self.html("</span>");
                self.code = Code::BetweenLines;
            } else {
                self.code = Code::InLine;
            }
        }
    }

    /// Ends the code block: an open last line gets its end tag.
    pub(super) fn end_code(&mut self) {
        if self.code == Code::InLine {
            self.html("</span>");
        }
        self.code = Code::Outside;
    }
}

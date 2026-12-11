//! Sections: each top-level heading starts a flat `<section class="block">`.
//!
//! Content before the first heading is a section without a name.

use super::Renderer;
use super::output::Op;

impl Renderer {
    /// Starts a section. `heading` is the block of the heading that starts it.
    /// The name is known at the end of the heading, so the second pass writes the tag.
    pub(super) fn start_section(&mut self, heading: Option<usize>) {
        self.end_section();
        self.ops.push(Op::Section { heading });
        self.section_open = true;
    }

    /// Closes the open section, if there is one.
    pub(super) fn end_section(&mut self) {
        if self.section_open {
            self.html("</section>");
            self.section_open = false;
        }
    }
}

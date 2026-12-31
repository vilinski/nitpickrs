//! Tables: each row is a block.

use super::Renderer;

impl Renderer {
    pub(super) fn start_row(&mut self) {
        self.cell = 0;
        if self.quote_depth == 0 {
            self.start_block("tr", "tr", None);
        } else {
            self.html("<tr>");
        }
    }

    pub(super) fn end_row(&mut self) {
        if self.quote_depth == 0 {
            self.close_block("tr");
        } else {
            self.html("</tr>");
        }
        self.plain(" ");
    }

    pub(super) fn end_table(&mut self) {
        if self.in_body {
            self.html("</tbody>");
        }
        self.in_body = false;
        self.html("</table></div>");
        self.plain(" ");
    }
}

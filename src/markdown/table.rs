//! Tables: each row is a block, and the notes of all rows go after the table.

use super::Renderer;
use super::output::Op;

impl Renderer {
    pub(super) fn start_row(&mut self) {
        self.cell = 0;
        if self.quote_depth == 0 {
            let idx = self.start_block("tr", "tr", None);
            self.table_rows.push(idx);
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
        // The notes of a row go after the table.
        for idx in std::mem::take(&mut self.table_rows) {
            self.ops.push(Op::Notes(idx));
        }
        self.plain(" ");
    }
}

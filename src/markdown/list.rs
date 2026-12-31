//! Lists and their items.

use super::Renderer;

impl Renderer {
    pub(super) fn start_list(&mut self, first: Option<u64>) {
        match first {
            None => self.html("<ul>"),
            Some(1) => self.html("<ol>"),
            Some(n) => self.html(&format!("<ol start=\"{n}\">")),
        }
    }

    pub(super) fn start_item(&mut self) {
        self.list_depth += 1;
        if self.quote_depth == 0 {
            self.start_block("li", "li", None);
        } else {
            self.html("<li>");
        }
    }

    pub(super) fn end_item(&mut self) {
        self.list_depth -= 1;
        if self.quote_depth == 0 {
            self.close_block("li");
        } else {
            self.html("</li>");
        }
        self.plain(" ");
    }
}

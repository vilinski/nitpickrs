//! Lists: each item is a block, and its notes go before its first nested list.

use super::output::Op;
use super::{Item, Renderer};

impl Renderer {
    pub(super) fn start_list(&mut self, first: Option<u64>) {
        // The notes of an item go before its first nested list.
        if self.quote_depth == 0
            && let Some(item) = self.items.last_mut()
            && let Some(idx) = item.block
            && !item.notes_done
        {
            item.notes_done = true;
            self.ops.push(Op::Notes(idx));
        }
        match first {
            None => self.html("<ul>"),
            Some(1) => self.html("<ol>"),
            Some(n) => self.html(&format!("<ol start=\"{n}\">")),
        }
    }

    pub(super) fn end_item(&mut self) {
        let item = self.items.pop();
        if let Some(Item {
            block: Some(idx),
            notes_done,
        }) = item
        {
            if !notes_done {
                self.ops.push(Op::Notes(idx));
            }
            self.close_block("li");
        } else {
            self.html("</li>");
        }
        self.plain(" ");
    }
}

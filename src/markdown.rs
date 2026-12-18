//! Renders a markdown file to safe HTML with addressed blocks.
//!
//! The page of `review` shows the plan, and the human gives notes to single blocks.
//! Each block gets an address, for example `h2:Rollout/p3` (see the plan, "Block addresses").
//! The renderer is an own small writer over the events of `pulldown-cmark`.
//! It does not use the HTML writer of the crate, because the page can run terminal commands:
//! only the tags that this file writes can reach the page.
//!
//! - Raw HTML of the file is shown as escaped text.
//!   An HTML block is a paragraph block with the class `raw`.
//! - Only a link to `http://` or `https://` is an `<a href>`. Other links show their text.
//! - An image shows only its alt text.
//! - Each top-level heading starts a flat `<section class="block">` that holds its content.
//!   A table is in a `<div class="table-wrap">`, and each line of a code block is a `<span class="code-line">`.
//! - A fenced `mermaid` block is a diagram block with an inline SVG (see [`crate::diagram`]).
//! - A table cell has the class `left`, `center` or `right` when the alignment row sets one.
//!
//! Every block element has `data-at` (the address), `data-q` (the first [`QUOTE_CHARS`]
//! characters of its text, left out when the text is empty) and `tabindex="0"`.

use std::collections::{HashMap, HashSet};

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::page::escape;

mod code;
mod mermaid;
mod output;
mod section;
use output::Op;
pub(crate) use output::collapse;

/// The number of characters of a block text that go into `data-q`.
pub const QUOTE_CHARS: usize = 80;

/// One block of the document that can get a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The address, for example `h2:Rollout/p3`.
    pub at: String,
    /// The plain text: each whitespace run is one space, and the text is trimmed.
    pub text: String,
    /// The byte offset in [`Document::html`] at which an earlier note for this block can be inserted.
    pub notes_at: usize,
    /// The text of the nearest top-level heading above, or of the block itself when it is
    /// such a heading. It is empty before the first heading.
    pub section: String,
}

/// The rendered file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// The HTML of the file.
    pub html: String,
    /// The blocks in the order in which they start.
    pub blocks: Vec<Block>,
}

/// A list item that is open.
struct Item {
    /// The block of the item. It is `None` inside a block quote.
    block: Option<usize>,
    /// The position for the notes is set.
    notes_done: bool,
}

#[derive(Default)]
struct Renderer {
    ops: Vec<Op>,
    /// The address, the raw text and the section (the block of its heading) of each block.
    blocks: Vec<(String, String, Option<usize>)>,
    /// The block of the heading of the open section.
    heading: Option<usize>,
    /// A section is open.
    section_open: bool,
    /// The state of the open code block or metadata block.
    code: code::Code,
    /// The open Mermaid block and the count of Mermaid blocks.
    mermaid: mermaid::Mermaid,
    /// The open blocks. The text goes to the last one.
    targets: Vec<usize>,
    /// The address of the nearest heading above.
    section: Option<String>,
    /// The number of blocks of each kind below the section.
    counts: HashMap<&'static str, usize>,
    used: HashSet<String>,
    /// The next number to try for a repeated heading.
    next_dup: HashMap<String, usize>,
    quote_depth: usize,
    items: Vec<Item>,
    table_rows: Vec<usize>,
    aligns: Vec<Alignment>,
    cell: usize,
    in_head: bool,
    in_body: bool,
    /// For each open link: it became an `<a>`.
    links: Vec<bool>,
    image_depth: usize,
}

/// Renders markdown to safe HTML and lists its blocks.
#[must_use]
pub fn render(src: &str) -> Document {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut r = Renderer::default();
    for event in Parser::new_ext(src, options) {
        r.event(event);
    }
    r.end_section();
    output::build(r.ops, &r.blocks)
}

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn is_web_link(url: &str) -> bool {
    ["http://", "https://"].iter().any(|prefix| {
        url.as_bytes()
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
    })
}

impl Renderer {
    fn html(&mut self, s: &str) {
        if let Some(Op::Html(last)) = self.ops.last_mut() {
            last.push_str(s);
        } else {
            self.ops.push(Op::Html(s.to_owned()));
        }
    }

    /// Adds text to the open block and to the HTML.
    fn text(&mut self, s: &str) {
        self.html(&escape(s));
        self.plain(s);
    }

    /// Adds text to the open block only.
    fn plain(&mut self, s: &str) {
        if let Some(&idx) = self.targets.last() {
            self.blocks[idx].1.push_str(s);
        }
    }

    /// A paragraph or a heading is a block only at the top level.
    fn top_level(&self) -> bool {
        self.quote_depth == 0 && self.items.is_empty()
    }

    fn new_block(&mut self, at: String, tag: &str, class: Option<&'static str>) -> usize {
        let idx = self.blocks.len();
        self.blocks.push((at, String::new(), self.heading));
        self.targets.push(idx);
        self.ops.push(Op::Open {
            idx,
            tag: tag.to_owned(),
            class,
        });
        idx
    }

    fn start_block(&mut self, kind: &'static str, tag: &str, class: Option<&'static str>) -> usize {
        let at = self.next_at(kind);
        self.new_block(at, tag, class)
    }

    /// Closes the open block. The text of the block is complete after this.
    fn close_block(&mut self, tag: &str) -> usize {
        self.html(&format!("</{tag}>"));
        self.targets.pop().unwrap_or_default()
    }

    /// Closes a block and sets the position for its notes directly after it.
    fn end_block(&mut self, tag: &str) {
        let idx = self.close_block(tag);
        self.ops.push(Op::Notes(idx));
    }

    fn open_or_plain(&mut self, kind: &'static str, tag: &str, class: Option<&'static str>) {
        if self.top_level() {
            self.start_block(kind, tag, class);
        } else if let Some(class) = class {
            self.html(&format!("<{tag} class=\"{class}\">"));
        } else {
            self.html(&format!("<{tag}>"));
        }
    }

    fn close_or_plain(&mut self, tag: &str) {
        if self.top_level() {
            self.end_block(tag);
        } else {
            self.html(&format!("</{tag}>"));
        }
        self.plain(" ");
    }

    fn event(&mut self, event: Event<'_>) {
        if !self.section_open && !matches!(event, Event::Start(Tag::Heading { .. })) {
            self.start_section(None);
        }
        match event {
            Event::Text(s) if self.in_mermaid() => self.mermaid_text(&s),
            Event::Text(s) if self.code != code::Code::Outside => self.code_text(&s),
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(s)
            | Event::Html(s)
            | Event::InlineHtml(s)
            | Event::InlineMath(s)
            | Event::DisplayMath(s) => self.text(&s),
            Event::Code(s) => {
                if self.image_depth == 0 {
                    self.html(&format!("<code>{}</code>", escape(&s)));
                    self.plain(&s);
                } else {
                    self.text(&s);
                }
            }
            Event::SoftBreak => {
                self.html("\n");
                self.plain(" ");
            }
            Event::HardBreak => {
                self.html("<br>");
                self.plain(" ");
            }
            Event::Rule => {
                self.html("<hr>");
                self.plain(" ");
            }
            Event::TaskListMarker(done) => {
                // The box only shows the state: no input, no tabindex, no click action.
                self.html(&format!(r#"<span class="task" role="checkbox" aria-checked="{done}" aria-readonly="true"></span>"#));
                self.plain(if done { "[x] " } else { "[ ] " });
            }
            Event::FootnoteReference(_) => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => self.open_or_plain("p", "p", None),
            Tag::HtmlBlock => self.open_or_plain("p", "p", Some("raw")),
            Tag::Heading { level, .. } => {
                let tag = format!("h{}", heading_level(level));
                if self.top_level() {
                    // The address is known when the text is complete.
                    self.heading = Some(self.blocks.len());
                    self.start_section(self.heading);
                    self.new_block(String::new(), &tag, None);
                } else {
                    self.html(&format!("<{tag}>"));
                }
            }
            Tag::BlockQuote(_) => {
                if self.quote_depth == 0 {
                    self.start_block("quote", "blockquote", None);
                } else {
                    self.html("<blockquote>");
                }
                self.quote_depth += 1;
            }
            Tag::CodeBlock(CodeBlockKind::Fenced(info))
                if self.quote_depth == 0 && mermaid::is_mermaid(&info) =>
            {
                self.start_mermaid();
            }
            Tag::CodeBlock(_) | Tag::MetadataBlock(_) => {
                self.code = code::Code::BetweenLines;
                if self.quote_depth == 0 {
                    self.start_block("code", "pre", None);
                    self.html("<code>");
                } else {
                    self.html("<pre><code>");
                }
            }
            Tag::List(first) => self.start_list(first),
            Tag::Item => {
                let block = if self.quote_depth == 0 {
                    Some(self.start_block("li", "li", None))
                } else {
                    self.html("<li>");
                    None
                };
                self.items.push(Item {
                    block,
                    notes_done: false,
                });
            }
            Tag::Table(aligns) => {
                self.aligns = aligns;
                self.in_body = false;
                self.html("<div class=\"table-wrap\"><table>");
            }
            Tag::TableHead => {
                self.in_head = true;
                self.html("<thead>");
                self.start_row();
            }
            Tag::TableRow => {
                if !self.in_body {
                    self.in_body = true;
                    self.html("<tbody>");
                }
                self.start_row();
            }
            Tag::TableCell => {
                let tag = if self.in_head { "th" } else { "td" };
                match self.aligns.get(self.cell) {
                    Some(Alignment::Left) => self.html(&format!("<{tag} class=\"left\">")),
                    Some(Alignment::Center) => self.html(&format!("<{tag} class=\"center\">")),
                    Some(Alignment::Right) => self.html(&format!("<{tag} class=\"right\">")),
                    _ => self.html(&format!("<{tag}>")),
                }
            }
            Tag::Link { dest_url, .. } => {
                let active = self.image_depth == 0 && is_web_link(&dest_url);
                if active {
                    self.html(&format!("<a href=\"{}\">", escape(&dest_url)));
                }
                self.links.push(active);
            }
            Tag::Image { .. } => self.image_depth += 1,
            Tag::Emphasis => self.inline("<em>"),
            Tag::Strong => self.inline("<strong>"),
            Tag::Strikethrough => self.inline("<del>"),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::HtmlBlock => self.close_or_plain("p"),
            TagEnd::Heading(level) => self.end_heading(heading_level(level)),
            TagEnd::BlockQuote(_) => {
                self.quote_depth -= 1;
                if self.quote_depth == 0 {
                    self.end_block("blockquote");
                } else {
                    self.html("</blockquote>");
                }
                self.plain(" ");
            }
            TagEnd::CodeBlock if self.in_mermaid() => self.end_mermaid(),
            TagEnd::CodeBlock | TagEnd::MetadataBlock(_) => {
                self.end_code();
                self.html("</code>");
                if self.quote_depth == 0 {
                    self.end_block("pre");
                } else {
                    self.html("</pre>");
                }
                self.plain(" ");
            }
            TagEnd::List(ordered) => {
                self.html(if ordered { "</ol>" } else { "</ul>" });
                self.plain(" ");
            }
            TagEnd::Item => self.end_item(),
            TagEnd::Table => self.end_table(),
            TagEnd::TableHead => {
                self.end_row();
                self.html("</thead>");
                self.in_head = false;
            }
            TagEnd::TableRow => self.end_row(),
            TagEnd::TableCell => {
                self.html(if self.in_head { "</th>" } else { "</td>" });
                self.plain(" ");
                self.cell += 1;
            }
            TagEnd::Link => {
                if self.links.pop() == Some(true) {
                    self.html("</a>");
                }
            }
            TagEnd::Image => self.image_depth = self.image_depth.saturating_sub(1),
            TagEnd::Emphasis => self.inline("</em>"),
            TagEnd::Strong => self.inline("</strong>"),
            TagEnd::Strikethrough => self.inline("</del>"),
            _ => {}
        }
    }

    /// Writes an inline tag. An image shows only its alt text, so it has none.
    fn inline(&mut self, tag: &str) {
        if self.image_depth == 0 {
            self.html(tag);
        }
    }

    fn start_list(&mut self, first: Option<u64>) {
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

    fn end_item(&mut self) {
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

    fn end_heading(&mut self, level: u8) {
        if !self.top_level() {
            self.html(&format!("</h{level}>"));
            self.plain(" ");
            return;
        }
        let idx = self.close_block(&format!("h{level}"));
        self.ops.push(Op::Notes(idx));
        let base = format!("h{level}:{}", collapse(&self.blocks[idx].1));
        let mut at = base.clone();
        if self.used.contains(&at) {
            let next = self.next_dup.entry(base.clone()).or_insert(2);
            loop {
                at = format!("{base}#{next}");
                *next += 1;
                if !self.used.contains(&at) {
                    break;
                }
            }
        }
        self.used.insert(at.clone());
        self.blocks[idx].0.clone_from(&at);
        self.section = Some(at);
        self.counts.clear();
    }

    fn start_row(&mut self) {
        self.cell = 0;
        if self.quote_depth == 0 {
            let idx = self.start_block("tr", "tr", None);
            self.table_rows.push(idx);
        } else {
            self.html("<tr>");
        }
    }

    fn end_row(&mut self) {
        if self.quote_depth == 0 {
            self.close_block("tr");
        } else {
            self.html("</tr>");
        }
        self.plain(" ");
    }

    fn end_table(&mut self) {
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

//! Review a plan and remove only the text that the agent marked for removal.
//! Markdown events distinguish the markers from examples in code and metadata.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::ops::Range;

use super::output::address;
use super::{
    Block, Document, Event, Parser, REVIEW_OPTIONS, Renderer, Tag, TagEnd, collapse, escape,
    plain_with_options,
};

const OPEN: &str = "<!-- nitpickrs:open -->";
const RESOLVED: &str = "<!-- nitpickrs:resolved -->";
const END: &str = "<!-- /nitpickrs -->";
const DELETE: &str = "<!-- nitpickrs:delete -->";

/// A plan with review marks and its final text, if it has marks.
pub struct Plan {
    /// The plan with the discussions for the review page.
    pub document: Document,
    /// The same plan after cleanup, without controls or addresses.
    pub preview: Option<String>,
    /// The number of open discussions.
    pub(crate) open: usize,
    /// The number of resolved discussions without a last message of the agent.
    pub(crate) unanswered: usize,
    /// What the user said in all discussions.
    pub(crate) messages: Vec<Said>,
}

/// The lines of the user between 2 messages of the agent. 1 message can have several lines.
pub(crate) struct Said {
    /// The address of the discussion.
    pub(crate) at: String,
    /// Each line without and with the name of its author.
    pub(crate) lines: Vec<[String; 2]>,
}

/// The parts of these lines that are this message. The parts do not overlap.
pub(crate) fn parts(lines: &[[String; 2]], text: &str) -> Vec<Range<usize>> {
    /// The number of the first lines that are the message. It is a loop, because a message can have
    /// more lines than the stack has room for calls.
    fn length(lines: &[[String; 2]], text: &str) -> Option<usize> {
        let mut open = vec![(0, text)];
        // The 2 forms of a line can lead to the same rest. Without this set, the steps double with
        // each line.
        let mut seen = HashSet::new();
        while let Some((n, text)) = open.pop() {
            if !seen.insert((n, text.len())) {
                continue;
            }
            for line in lines.get(n).into_iter().flatten() {
                match text.strip_prefix(line.as_str()) {
                    Some("") => return Some(n + 1),
                    Some(rest) => open.extend(rest.strip_prefix(' ').map(|rest| (n + 1, rest))),
                    None => {}
                }
            }
        }
        None
    }
    let mut parts = Vec::new();
    let mut start = 0;
    while start < lines.len() {
        let end = start + length(&lines[start..], text).unwrap_or(0);
        if end > start {
            parts.push(start..end);
        }
        start = end.max(start + 1);
    }
    parts
}

/// A review mark that prevents cleanup.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A marker is incomplete, misplaced or has unexpected content.
    #[error("line {0}: invalid nitpickrs review mark")]
    Invalid(usize),
    /// The agent must address the open discussion first.
    #[error("line {0}: resolve the open discussion before cleanup")]
    Open(usize),
    /// The last message of a resolved discussion is not from the agent.
    #[error("line {0}: add the reply of the agent to the resolved discussion before cleanup")]
    Unanswered(usize),
}

fn line(src: &str, pos: usize) -> usize {
    src[..pos].bytes().filter(|&b| b == b'\n').count() + 1
}

/// Reads the plan for review. Open discussions stay visible until the agent resolves them.
///
/// # Errors
///
/// Returns an error for a malformed review mark.
pub fn review(src: &str) -> Result<Plan, Error> {
    let mut r = Renderer::default();
    let src = without_bom(src);
    let mut changes = scan(src, Some(&mut r))?;
    let mut diagrams = r.mermaid.count();
    let document = r.build_review();
    let (open, unanswered) = (changes.open_count, changes.unanswered_count);
    let messages = std::mem::take(&mut changes.messages);
    let preview = (!changes.removals.is_empty())
        .then(|| plain_with_options(&changes.apply(src), &mut diagrams, REVIEW_OPTIONS));
    Ok(Plan {
        document,
        preview,
        open,
        unanswered,
        messages,
    })
}

/// Removes discussions, marked deletions and their separators.
/// If a deletion fills a list item, heading or text line, it removes that line.
///
/// # Errors
///
/// Returns an error if a discussion is open, if a resolved discussion does not end with a
/// message of the agent, or if a review mark is malformed.
pub fn clean(src: &str) -> Result<String, Error> {
    let body = without_bom(src);
    let changes = scan(body, None)?;
    if let Some(pos) = changes.open {
        return Err(Error::Open(line(body, pos)));
    }
    if let Some(pos) = changes.unanswered {
        return Err(Error::Unanswered(line(body, pos)));
    }
    let mut out = changes.apply(body);
    if src.len() != body.len() {
        out.insert(0, '\u{feff}');
    }
    Ok(out)
}

fn without_bom(src: &str) -> &str {
    src.strip_prefix('\u{feff}').unwrap_or(src)
}

#[derive(Default)]
struct Changes {
    removals: Vec<Range<usize>>,
    open: Option<usize>,
    open_count: usize,
    unanswered: Option<usize>,
    unanswered_count: usize,
    messages: Vec<Said>,
}

impl Changes {
    fn apply(self, src: &str) -> String {
        let mut out = String::with_capacity(src.len());
        let mut start = 0;
        for range in self.removals {
            out.push_str(&src[start..range.start]);
            start = range.end;
        }
        out.push_str(&src[start..]);
        out
    }
}

fn reserved(text: &str) -> bool {
    text.starts_with("<!-- nitpickrs:") || text.starts_with("<!-- /nitpickrs")
}

fn contains_mark(text: &str) -> bool {
    text.contains("<!-- nitpickrs:") || text.contains("<!-- /nitpickrs")
}

/// Keep one blank line between the blocks on either side of a discussion.
fn separator_end(src: &str, pos: usize, end: usize) -> usize {
    let before = &src[..pos];
    let after = &src[end..];
    let blank = if after.starts_with("\r\n") {
        2
    } else {
        usize::from(after.starts_with('\n'))
    };
    if before.is_empty() || before.ends_with("\n\n") || before.ends_with("\n\r\n") {
        end + blank
    } else if blank == 0 && !after.is_empty() {
        end - if src[..end].ends_with("\r\n") { 2 } else { 1 }
    } else {
        end
    }
}

fn line_marker(prefix: &str) -> bool {
    if !prefix.is_empty() && !prefix.ends_with([' ', '\t']) {
        return false;
    }
    let marker = prefix.trim();
    matches!(
        marker,
        "" | "-" | "+" | "*" | "#" | "##" | "###" | "####" | "#####" | "######"
    ) || marker
        .strip_suffix(['.', ')'])
        .is_some_and(|n| !n.is_empty() && n.len() <= 9 && n.bytes().all(|b| b.is_ascii_digit()))
}

fn deletion(src: &str, start: usize, end: usize) -> Range<usize> {
    let after = &src[end..];
    let before = &src[..start];
    let tail = after.trim_start_matches([' ', '\t']);
    if tail.is_empty() || tail.starts_with('\n') || tail.starts_with("\r\n") {
        let line = before.rfind('\n').map_or(0, |i| i + 1);
        if line_marker(&before[line..]) {
            return line..end + after.find('\n').map_or(after.len(), |i| i + 1);
        }
    }
    // A replacement may start inside emphasis, a link label or parentheses.
    let prefix = before.trim_end_matches(['*', '_']);
    let separated = prefix.is_empty()
        || prefix.ends_with(char::is_whitespace)
        || prefix.ends_with(['(', '[', '{', '"', '\'', '«', '“', '‘']);
    start..end + usize::from(separated && after.starts_with(' '))
}

fn scan(src: &str, mut renderer: Option<&mut Renderer>) -> Result<Changes, Error> {
    let mut changes = Changes::default();
    let mut skip = 0;
    let mut strike: Option<Range<usize>> = None;
    let mut depth = 0usize;
    for (event, range) in Parser::new_ext(src, REVIEW_OPTIONS).into_offset_iter() {
        let pos = range.start;
        if pos < skip {
            continue;
        }
        let text = src[range.clone()].trim_end();
        let invalid = || Error::Invalid(line(src, pos));
        match &event {
            Event::Start(Tag::HtmlBlock) if reserved(text) => {
                let before = &src[..pos];
                if depth != 0
                    || !matches!(text, OPEN | RESOLVED)
                    || !(before.is_empty() || before.ends_with('\n'))
                {
                    return Err(invalid());
                }
                let open = text == OPEN;
                let (messages, end) = thread(src, range.end).ok_or_else(invalid)?;
                if open {
                    changes.open.get_or_insert(pos);
                    changes.open_count += 1;
                } else if !answered(messages) {
                    changes.unanswered.get_or_insert(pos);
                    changes.unanswered_count += 1;
                }
                if let Some(r) = renderer.as_deref_mut() {
                    let at = r.discussion(messages, open);
                    user_messages(messages, &at, &mut changes.messages);
                }
                skip = end;
                changes.removals.push(pos..separator_end(src, pos, end));
                continue;
            }
            Event::Text(_) if strike.is_some() && reserved(&src[pos..]) => return Err(invalid()),
            Event::InlineHtml(_) if reserved(text) => {
                let Some(old) = strike.take() else {
                    return Err(invalid());
                };
                let start = old.start;
                if text != DELETE
                    || old.end != pos
                    || !src[start..pos].starts_with("~~")
                    || src[start..pos].contains(['\n', '\r'])
                {
                    return Err(invalid());
                }
                let removal = deletion(src, start, range.end);
                if changes
                    .removals
                    .last()
                    .is_some_and(|r| r.end > removal.start)
                {
                    return Err(invalid());
                }
                changes.removals.push(removal);
                continue;
            }
            // An HTML block can consume the next lines up to a blank line.
            // A pair of horizontal rules can also look like a metadata block.
            Event::Html(_) if contains_mark(text) => return Err(invalid()),
            Event::Start(Tag::MetadataBlock(_)) if pos != 0 && contains_mark(text) => {
                return Err(invalid());
            }
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
        strike = matches!(event, Event::End(TagEnd::Strikethrough)).then_some(range);
        if let Some(r) = renderer.as_deref_mut() {
            r.event(event);
        }
    }
    Ok(changes)
}

/// Accept only quoted messages. A missing end marker cannot take the rest of the plan.
fn thread(src: &str, start: usize) -> Option<(&str, usize)> {
    let mut pos = start;
    let mut message = false;
    for raw in src[start..].split_inclusive('\n') {
        let s = raw.trim_end();
        if s == END && message {
            return Some((&src[start..pos], pos + raw.len()));
        }
        // A renderer can read a single carriage return as a new line, and it would hide a message.
        if s.contains('\r') {
            return None;
        }
        if s != ">" {
            let body = s
                .strip_prefix("> 💬 ")
                .or_else(|| s.strip_prefix("> 🤖 "))?;
            if body.is_empty() {
                return None;
            }
            message = true;
        }
        pos += raw.len();
    }
    None
}

/// Adds the lines of the user in 1 discussion.
fn user_messages(thread: &str, at: &str, out: &mut Vec<Said>) {
    let mut open = false;
    for raw in thread.lines().map(str::trim_end).filter(|s| *s != ">") {
        let Some(body) = raw.strip_prefix("> 💬 ") else {
            open = false;
            continue;
        };
        let full = collapse(body);
        let text = full
            .split_once(" · ")
            .map_or_else(|| full.clone(), |(_, text)| text.to_owned());
        if !open {
            out.push(Said {
                at: at.to_owned(),
                lines: Vec::new(),
            });
            open = true;
        }
        if let Some(said) = out.last_mut() {
            said.lines.push([text, full]);
        }
    }
}

/// The last message is from the agent.
fn answered(messages: &str) -> bool {
    messages
        .lines()
        .rfind(|s| s.trim_end() != ">")
        .is_some_and(|s| s.starts_with("> 🤖 "))
}

impl Renderer {
    /// Writes a discussion and returns its address, for example `h2:Storage/d1`.
    fn discussion(&mut self, messages: &str, open: bool) -> String {
        if !self.section_open {
            self.start_section(None);
        }
        let (attr, status) = if open {
            (" open", "🟠 Open")
        } else {
            ("", "🟢 Resolved")
        };
        let lines: Vec<&str> = messages
            .lines()
            .filter_map(|s| s.trim_end().strip_prefix("> "))
            .collect();
        let at = self.next_at("d");
        let text = collapse(&lines.join(" "));
        let mut html = format!("<details{attr}");
        address(&mut html, &at, &text);
        self.blocks.push(Block {
            at: at.clone(),
            text,
        });
        let first = escape(lines.first().copied().unwrap_or_default());
        let _ = write!(html, "><summary>{status}<span> · {first}</span></summary>");
        for message in lines {
            let _ = write!(html, "<div>{}</div>", escape(message));
        }
        html.push_str("</details>");
        self.html(&html);
        at
    }
}

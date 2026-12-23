//! Parser for the `ask` input format.
//!
//! A question file is a markdown-like text with 1 to 9 questions. A question has:
//!
//! - a frontmatter block between two `---` lines,
//! - a context: all markdown before the first option,
//! - one option for each `- ` line at column 0.
//!
//! Indented lines below an option are its pros (`+ `), its cons (`- `), its pictures
//! (`![text](path)`) and its diagram (a `mermaid` fence).
//! A line in a code fence always belongs to the fence.

use std::ops::Range;
use std::path::Path;

use crate::markdown::{fence, is_mermaid};

mod option;
pub mod picture;
pub use option::MAX_PICTURES;
use option::parse_options;
use picture::{Loader, Picture};

/// The largest number of questions in a file.
pub const MAX_QUESTIONS: usize = 9;

/// The line around a frontmatter. After the options it starts the next question.
const RULE: &str = "---";

/// One question with its options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The question text.
    pub ask: String,
    /// True when the human may select several options.
    pub multi: bool,
    /// The markdown above the options. Empty when there is none.
    pub context: String,
    /// The options, in file order. Never empty.
    pub options: Vec<Choice>,
}

/// One option of a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The id in the answer JSON, built from the label with [`slug`]. Unique in a question.
    pub id: String,
    /// The label on the card.
    pub label: String,
    /// The grey line below the label.
    pub subtitle: Option<String>,
    /// True when the label starts with `*`.
    pub recommended: bool,
    /// The reasons for this option.
    pub pros: Vec<String>,
    /// The reasons against this option.
    pub cons: Vec<String>,
    /// The pictures, at most [`MAX_PICTURES`].
    pub pictures: Vec<Picture>,
    /// The Mermaid source of the diagram.
    pub diagram: Option<String>,
}

/// A line of the file without its line break.
#[derive(Debug, Clone, Copy)]
struct Line<'a> {
    /// The 1-based line number.
    no: usize,
    /// The byte offset in the file.
    start: usize,
    text: &'a str,
}

/// A parse error with the 1-based line where the problem is.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("line {line}: {message}")]
pub struct ParseError {
    /// The 1-based line number.
    pub line: usize,
    /// What is wrong on that line.
    pub message: String,
}

impl ParseError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

/// Builds the option id from a label.
///
/// Unicode letters and digits stay, in lowercase.
/// Every run of other characters becomes one `-`.
/// A `-` at the start or end is dropped.
#[must_use]
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in s.chars() {
        if c.is_alphanumeric() {
            if gap && !out.is_empty() {
                out.push('-');
            }
            gap = false;
            out.extend(c.to_lowercase());
        } else {
            gap = true;
        }
    }
    out
}

/// Parses the text of a question file. A relative picture path starts at the working folder.
///
/// # Errors
///
/// Returns [`ParseError`] with the line of the first problem in the file.
pub fn parse(src: &str) -> Result<Vec<Question>, ParseError> {
    parse_in(src, Path::new(""))
}

/// Parses the text of a question file and reads its pictures.
/// A relative picture path starts at `dir`, the folder of the question file.
///
/// The result has 1 to [`MAX_QUESTIONS`] questions in file order.
///
/// # Errors
///
/// Returns [`ParseError`] with the line of the first problem in the file.
pub fn parse_in(src: &str, dir: &Path) -> Result<Vec<Question>, ParseError> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let lines = lines(src);
    if lines.first().map(|l| l.text) != Some(RULE) {
        return Err(ParseError::new(1, "the first line must be `---`"));
    }
    let mut pictures = Loader::new(dir);
    let mut questions = Vec::new();
    // The index of the line `---` that starts the question.
    let mut start = 0;
    while let Some(first) = lines.get(start) {
        if questions.len() == MAX_QUESTIONS {
            return Err(ParseError::new(
                first.no,
                format!("a file can have at most {MAX_QUESTIONS} questions"),
            ));
        }
        let end = lines
            .iter()
            .skip(start + 1)
            .position(|l| l.text == RULE)
            .map(|p| p + start + 1)
            .ok_or_else(|| ParseError::new(first.no, "the frontmatter is not closed with `---`"))?;
        let end_line = lines[end].no;
        let (ask, multi) = parse_frontmatter(&lines[start + 1..end], end_line)?;
        let body = &lines[end + 1..];
        let count = context_lines(src, body)?;
        if let Some(rule) = body.get(count).filter(|l| l.text == RULE) {
            return Err(ParseError::new(
                rule.no,
                "at least one option is required before this `---` \
                 (write a rule in the context as `***`)",
            ));
        }
        let (options, used) = parse_options(&body[count..], end_line, &mut pictures)?;
        questions.push(Question {
            ask,
            multi,
            context: context(src, body, count),
            options,
        });
        start = end + 1 + count + used;
    }
    Ok(questions)
}

/// The lines of the file with their numbers and places.
fn lines(src: &str) -> Vec<Line<'_>> {
    let mut start = 0;
    src.split_inclusive('\n')
        .enumerate()
        .map(|(i, raw)| {
            let text = raw.strip_suffix('\n').unwrap_or(raw);
            let line = Line {
                no: i + 1,
                start,
                text: text.strip_suffix('\r').unwrap_or(text),
            };
            start += raw.len();
            line
        })
        .collect()
}

/// The number of lines before the first option or the next question.
/// A line in a code fence is neither of them.
fn context_lines(src: &str, body: &[Line<'_>]) -> Result<usize, ParseError> {
    let Some(first) = body.first() else {
        return Ok(0);
    };
    let text = &src[first.start..];
    let fences = fence::fences(text);
    let count = body
        .iter()
        .position(|l| {
            (l.text == RULE || l.text.starts_with("- "))
                && !fences.iter().any(|f| f.contains(&(l.start - first.start)))
        })
        .unwrap_or(body.len());
    let end = body
        .get(count)
        .map_or(text.len(), |l| l.start - first.start);
    let open = fences
        .iter()
        .take_while(|f| f.start < end)
        .find(|f| holds_diagram_opening(&text[f.start..f.end]))
        .or_else(|| {
            fences
                .last()
                .filter(|f| count == body.len() && is_open(text, f))
        });
    if let Some(open) = open
        && let Some(line) = body.iter().rfind(|l| l.start - first.start <= open.start)
    {
        return Err(ParseError::new(line.no, "the code fence is not closed"));
    }
    Ok(count)
}

/// Tells if a code fence holds the opening line of a `mermaid` fence with the same mark
/// and at least the same length.
///
/// Then the closing line of that diagram ends the outer fence, and the options between them
/// are lost. A longer outer fence or one with the other mark can show such an example.
fn holds_diagram_opening(block: &str) -> bool {
    let mut lines = block.lines();
    let Some((mark, len, _)) = lines.next().and_then(fence::opening) else {
        return false;
    };
    lines
        .filter_map(fence::opening)
        .any(|(m, l, info)| m == mark && l >= len && is_mermaid(info))
}

/// Tells if a code fence goes to the end of the text because it has no closing line.
fn is_open(text: &str, range: &Range<usize>) -> bool {
    let mut lines = text[range.clone()].lines();
    let closed = lines
        .next()
        .and_then(fence::opening)
        .is_some_and(|(mark, len, _)| lines.last().is_some_and(|l| fence::closes(l, mark, len)));
    !closed && text[range.end..].trim().is_empty()
}

/// The markdown of the first `count` lines, or an empty text when they are blank.
fn context(src: &str, body: &[Line<'_>], count: usize) -> String {
    let Some(first) = body.first() else {
        return String::new();
    };
    let end = body.get(count).map_or(src.len(), |l| l.start);
    let text = &src[first.start..end];
    if text.trim().is_empty() {
        String::new()
    } else {
        text.to_owned()
    }
}

fn parse_frontmatter(lines: &[Line<'_>], end_line: usize) -> Result<(String, bool), ParseError> {
    let mut ask: Option<String> = None;
    let mut multi: Option<bool> = None;
    for &Line { no, text: line, .. } in lines {
        if line.trim().is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            return Err(ParseError::new(
                no,
                "a frontmatter line must be `key: value`",
            ));
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "ask" => {
                if ask.is_some() {
                    return Err(ParseError::new(no, "duplicate key `ask`"));
                }
                if value.is_empty() {
                    return Err(ParseError::new(no, "`ask` must not be empty"));
                }
                ask = Some(value.to_string());
            }
            "multi" => {
                if multi.is_some() {
                    return Err(ParseError::new(no, "duplicate key `multi`"));
                }
                multi = Some(match value {
                    "true" => true,
                    "false" => false,
                    _ => {
                        return Err(ParseError::new(
                            no,
                            format!("`multi` must be `true` or `false`, not `{value}`"),
                        ));
                    }
                });
            }
            _ => return Err(ParseError::new(no, format!("unknown key `{key}`"))),
        }
    }
    let ask = ask.ok_or_else(|| ParseError::new(end_line, "missing required key `ask`"))?;
    Ok((ask, multi.unwrap_or(false)))
}

#[cfg(test)]
mod tests;

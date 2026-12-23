//! The code fences of a text, for the parser of the `ask` format.
//!
//! The parser splits a file into contexts and options before the render.
//! It takes the fences from the same markdown parser, so both see the same code blocks.

use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag};

use super::PLAIN_OPTIONS;

/// The byte ranges of the fenced code blocks of a text, in file order.
///
/// A range holds the opening and the closing line. A block without a closing line goes to
/// the end of the text or of the list item or quote that holds it.
pub(crate) fn fences(src: &str) -> Vec<Range<usize>> {
    Parser::new_ext(src, PLAIN_OPTIONS)
        .into_offset_iter()
        .filter(|(event, _)| {
            matches!(
                event,
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_)))
            )
        })
        .map(|(_, range)| range)
        .collect()
}

/// The fence characters at the start of a line, for example 3 and `` ` ``, and the text after them.
///
/// `None` when the line does not open a code fence. Spaces at the start do not count.
pub(crate) fn opening(line: &str) -> Option<(char, usize, &str)> {
    let text = line.trim_start();
    let mark = text.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let info = text.trim_start_matches(mark);
    let len = text.len() - info.len();
    (len >= 3 && !(mark == '`' && info.contains('`'))).then_some((mark, len, info))
}

/// Tells if a line closes a code fence of `len` characters `mark`.
pub(crate) fn closes(line: &str, mark: char, len: usize) -> bool {
    let text = line.trim();
    text.len() >= len && text.chars().all(|c| c == mark)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fence_range_holds_all_its_lines() {
        let src = "text\n\n~~~\n- a\n---\n~~~\n\n- b\n";
        let found: Vec<&str> = fences(src).into_iter().map(|r| &src[r]).collect();
        assert_eq!(found, ["~~~\n- a\n---\n~~~"]);
    }

    #[test]
    fn an_opening_line_needs_three_marks() {
        assert_eq!(opening("  ```mermaid"), Some(('`', 3, "mermaid")));
        assert_eq!(opening("~~~~ x"), Some(('~', 4, " x")));
        assert_eq!(opening("``x"), None);
        assert_eq!(opening("```a``` b"), None);
        assert!(closes("  ```` ", '`', 3));
        assert!(!closes("``", '`', 3));
        assert!(!closes("~~~", '`', 3));
    }
}

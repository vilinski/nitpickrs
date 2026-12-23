//! The options of a question: the option lines and the indented lines below them.

use std::collections::HashMap;

use super::picture::Loader;
use super::{Choice, Line, ParseError, RULE, slug};
use crate::markdown::{fence, is_mermaid};

/// The largest number of pictures of an option.
pub const MAX_PICTURES: usize = 3;

/// Parses the options up to the next question or the end of the file.
/// The second value is the number of lines that belong to them.
pub(super) fn parse_options(
    lines: &[Line<'_>],
    end_line: usize,
    pictures: &mut Loader<'_>,
) -> Result<(Vec<Choice>, usize), ParseError> {
    let mut options: Vec<Choice> = Vec::new();
    let mut first_line: HashMap<String, usize> = HashMap::new();
    let mut at = 0;
    while let Some(&Line { no, text: line, .. }) = lines.get(at) {
        if line == RULE {
            break;
        }
        at += 1;
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with([' ', '\t']) {
            // The context ends at the first option, so an option is above this line.
            let Some(option) = options.last_mut() else {
                return Err(ParseError::new(
                    no,
                    "an indented line needs an option above it",
                ));
            };
            if fence::opening(line).is_some() {
                at += parse_diagram(option, &lines[at - 1..])?;
            } else {
                parse_detail(option, no, line.trim(), pictures)?;
            }
        } else if let Some(rest) = line.strip_prefix("- ") {
            let option = parse_option(no, rest)?;
            if let Some(first) = first_line.get(&option.id) {
                return Err(ParseError::new(
                    no,
                    format!("duplicate id `{}` (first used on line {first})", option.id),
                ));
            }
            first_line.insert(option.id.clone(), no);
            options.push(option);
        } else {
            return Err(ParseError::new(
                no,
                "expected an option line starting with `- `",
            ));
        }
    }
    if options.is_empty() {
        return Err(ParseError::new(end_line, "at least one option is required"));
    }
    Ok((options, at))
}

/// Adds a pro, a con or a picture to the option.
fn parse_detail(
    option: &mut Choice,
    no: usize,
    text: &str,
    pictures: &mut Loader<'_>,
) -> Result<(), ParseError> {
    if let Some(pro) = text.strip_prefix("+ ") {
        option.pros.push(pro.trim().to_string());
    } else if let Some(con) = text.strip_prefix("- ") {
        option.cons.push(con.trim().to_string());
    } else if text.starts_with("![") {
        if option.pictures.len() == MAX_PICTURES {
            return Err(ParseError::new(
                no,
                format!("an option can have at most {MAX_PICTURES} pictures"),
            ));
        }
        let picture = pictures
            .load(text)
            .map_err(|e| ParseError::new(no, e.to_string()))?;
        option.pictures.push(picture);
    } else {
        return Err(ParseError::new(
            no,
            "an indented line must start with `+ ` (pro), `- ` (con), `![` (picture) \
             or a `mermaid` fence (diagram)",
        ));
    }
    Ok(())
}

/// Adds the diagram whose fence opens at the first line.
/// Returns the number of lines after that line that belong to the fence.
fn parse_diagram(option: &mut Choice, lines: &[Line<'_>]) -> Result<usize, ParseError> {
    let Some((first, (mark, len, info))) = lines
        .first()
        .and_then(|l| fence::opening(l.text).map(|found| (l, found)))
    else {
        return Ok(0);
    };
    if !is_mermaid(info) {
        return Err(ParseError::new(
            first.no,
            "a code fence below an option must be a `mermaid` fence",
        ));
    }
    if option.diagram.is_some() {
        return Err(ParseError::new(
            first.no,
            "an option can have at most 1 diagram",
        ));
    }
    let indent = first.text.len() - first.text.trim_start().len();
    let mut source = String::new();
    for (i, line) in lines.iter().enumerate().skip(1) {
        if fence::closes(line.text, mark, len) {
            option.diagram = Some(source);
            return Ok(i);
        }
        // The next diagram opens here, so this one has no closing line.
        if fence::opening(line.text).is_some_and(|(_, _, info)| is_mermaid(info)) {
            break;
        }
        source.push_str(unindent(line.text, indent));
        source.push('\n');
    }
    Err(ParseError::new(first.no, "the code fence is not closed"))
}

/// The line without its first `indent` spaces or tabs.
fn unindent(line: &str, indent: usize) -> &str {
    let spaces = line
        .bytes()
        .take(indent)
        .take_while(|b| matches!(b, b' ' | b'\t'))
        .count();
    &line[spaces..]
}

fn parse_option(no: usize, rest: &str) -> Result<Choice, ParseError> {
    let (recommended, rest) = match rest.strip_prefix('*') {
        Some(r) => (true, r),
        None => (false, rest),
    };
    let (label, subtitle) = match rest.split_once('|') {
        Some((label, subtitle)) => (label.trim(), subtitle.trim()),
        None => (rest.trim(), ""),
    };
    if label.is_empty() {
        return Err(ParseError::new(no, "the option label is empty"));
    }
    let id = slug(label);
    if id.is_empty() {
        return Err(ParseError::new(
            no,
            format!("the label `{label}` gives an empty id"),
        ));
    }
    Ok(Choice {
        id,
        label: label.to_string(),
        subtitle: (!subtitle.is_empty()).then(|| subtitle.to_string()),
        recommended,
        pros: Vec::new(),
        cons: Vec::new(),
        pictures: Vec::new(),
        diagram: None,
    })
}

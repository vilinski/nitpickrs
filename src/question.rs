//! Parser for the `ask` input format.
//!
//! A question file is a markdown-like text: a frontmatter block between two `---`
//! lines, then one option for each `- ` line at column 0.
//! Indented `+ ` and `- ` lines below an option are its pros and cons.

use std::collections::HashMap;

/// One question with its options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The question text.
    pub ask: String,
    /// True when the human may select several options.
    pub multi: bool,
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

/// Parses the text of a question file.
///
/// # Errors
///
/// Returns [`ParseError`] with the line of the first problem in the file.
pub fn parse(src: &str) -> Result<Question, ParseError> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let lines: Vec<(usize, &str)> = src
        .lines()
        .enumerate()
        .map(|(i, line)| (i + 1, line))
        .collect();
    if lines.first().map(|l| l.1) != Some("---") {
        return Err(ParseError::new(1, "the first line must be `---`"));
    }
    let end = lines
        .iter()
        .skip(1)
        .position(|l| l.1 == "---")
        .map(|p| p + 1)
        .ok_or_else(|| ParseError::new(1, "the frontmatter is not closed with `---`"))?;
    let end_line = lines[end].0;
    let (ask, multi) = parse_frontmatter(&lines[1..end], end_line)?;
    let options = parse_body(&lines[end + 1..], end_line)?;
    Ok(Question {
        ask,
        multi,
        options,
    })
}

fn parse_frontmatter(
    lines: &[(usize, &str)],
    end_line: usize,
) -> Result<(String, bool), ParseError> {
    let mut ask: Option<String> = None;
    let mut multi: Option<bool> = None;
    for &(no, line) in lines {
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

fn parse_body(lines: &[(usize, &str)], end_line: usize) -> Result<Vec<Choice>, ParseError> {
    let mut options: Vec<Choice> = Vec::new();
    let mut first_line: HashMap<String, usize> = HashMap::new();
    for &(no, line) in lines {
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with([' ', '\t']) {
            let Some(option) = options.last_mut() else {
                return Err(ParseError::new(
                    no,
                    "an indented line needs an option above it",
                ));
            };
            let text = line.trim();
            if let Some(pro) = text.strip_prefix("+ ") {
                option.pros.push(pro.trim().to_string());
            } else if let Some(con) = text.strip_prefix("- ") {
                option.cons.push(con.trim().to_string());
            } else {
                return Err(ParseError::new(
                    no,
                    "an indented line must start with `+ ` (pro) or `- ` (con)",
                ));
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
    Ok(options)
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
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(src: &str) -> ParseError {
        parse(src).unwrap_err()
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn plan_example() {
        let src = "---\n\
                   ask: Which store for sessions?\n\
                   ---\n\
                   - *Redis | already runs the job queue\n\
                   \x20 + sub-ms reads\n\
                   \x20 - another service\n\
                   - Postgres table | no new service\n";
        let q = parse(src).unwrap();
        assert_eq!(q.ask, "Which store for sessions?");
        assert!(!q.multi);
        assert_eq!(q.options.len(), 2);
        let redis = &q.options[0];
        assert_eq!(redis.id, "redis");
        assert_eq!(redis.label, "Redis");
        assert_eq!(
            redis.subtitle.as_deref(),
            Some("already runs the job queue")
        );
        assert!(redis.recommended);
        assert_eq!(redis.pros, strings(&["sub-ms reads"]));
        assert_eq!(redis.cons, strings(&["another service"]));
        let pg = &q.options[1];
        assert_eq!(pg.id, "postgres-table");
        assert_eq!(pg.label, "Postgres table");
        assert_eq!(pg.subtitle.as_deref(), Some("no new service"));
        assert!(!pg.recommended);
        assert_eq!(pg.pros, [] as [String; 0]);
        assert_eq!(pg.cons, [] as [String; 0]);
    }

    #[test]
    fn multi_true() {
        let q = parse("---\nask: Pick\nmulti: true\n---\n- A\n- B\n").unwrap();
        assert!(q.multi);
        assert_eq!(q.options.len(), 2);
    }

    #[test]
    fn multi_false_is_accepted() {
        let q = parse("---\nask: Pick\nmulti: false\n---\n- A\n").unwrap();
        assert!(!q.multi);
    }

    #[test]
    fn crlf_input() {
        let src = "---\r\nask: Pick\r\nmulti: true\r\n---\r\n- *A | sub\r\n  + good\r\n  - bad\r\n- B\r\n";
        let q = parse(src).unwrap();
        assert_eq!(q.ask, "Pick");
        assert!(q.multi);
        assert_eq!(q.options[0].subtitle.as_deref(), Some("sub"));
        assert_eq!(q.options[0].pros, strings(&["good"]));
        assert_eq!(q.options[0].cons, strings(&["bad"]));
        assert_eq!(q.options[1].label, "B");
    }

    #[test]
    fn leading_bom_is_stripped() {
        let q = parse("\u{feff}---\nask: Pick\n---\n- A\n").unwrap();
        assert_eq!(q.ask, "Pick");
    }

    #[test]
    fn frontmatter_splits_at_first_colon_and_skips_empty_lines() {
        let q = parse("---\n\n  ask :  Why: because  \n\n---\n- A\n").unwrap();
        assert_eq!(q.ask, "Why: because");
    }

    #[test]
    fn star_with_spaces_and_several_recommended() {
        let q = parse("---\nask: Pick\n---\n- *   A\n- * B\n- C\n").unwrap();
        assert!(q.options[0].recommended);
        assert_eq!(q.options[0].label, "A");
        assert!(q.options[1].recommended);
        assert!(!q.options[2].recommended);
    }

    #[test]
    fn empty_subtitle_is_none() {
        let q = parse("---\nask: Pick\n---\n- A |   \n- B | x | y\n").unwrap();
        assert_eq!(q.options[0].subtitle, None);
        assert_eq!(q.options[1].subtitle.as_deref(), Some("x | y"));
    }

    #[test]
    fn blank_lines_and_tab_indent_in_body() {
        let src = "---\nask: Pick\n---\n\n- A\n\n\t+ p\n   \n\t- c\n";
        let q = parse(src).unwrap();
        assert_eq!(q.options[0].pros, strings(&["p"]));
        assert_eq!(q.options[0].cons, strings(&["c"]));
    }

    #[test]
    fn slug_cases() {
        assert_eq!(slug("Postgres table"), "postgres-table");
        assert_eq!(slug("  C++ / Rust!"), "c-rust");
        assert_eq!(slug("Ünïcode"), "ünïcode");
        assert_eq!(slug("Ревью плана"), "ревью-плана");
        assert_eq!(slug("Ревью v2"), "ревью-v2");
        assert_eq!(slug("ΑΒΓ δ"), "αβγ-δ");
        assert_eq!(slug("a---b"), "a-b");
        assert_eq!(slug("Option 2"), "option-2");
        assert_eq!(slug("!!!"), "");
        assert_eq!(slug(""), "");
    }

    #[test]
    fn error_no_frontmatter() {
        assert_eq!(err("- A\n").line, 1);
        assert_eq!(err("").line, 1);
        assert_eq!(err("\n---\nask: x\n---\n- A\n").line, 1);
    }

    #[test]
    fn error_unclosed_frontmatter() {
        let e = err("---\nask: x\n- A\n");
        assert_eq!(e.line, 1);
        assert!(e.message.contains("not closed"), "{e}");
    }

    #[test]
    fn error_missing_ask() {
        let e = err("---\nmulti: true\n---\n- A\n");
        assert_eq!(e.line, 3);
        assert!(e.message.contains("ask"), "{e}");
        let e = err("---\nask:   \n---\n- A\n");
        assert_eq!(e.line, 2);
    }

    #[test]
    fn error_unknown_key() {
        let e = err("---\nask: x\ncolor: red\n---\n- A\n");
        assert_eq!(e.line, 3);
        assert!(e.message.contains("color"), "{e}");
    }

    #[test]
    fn error_duplicate_key() {
        let e = err("---\nask: x\nask: y\n---\n- A\n");
        assert_eq!(e.line, 3);
        let e = err("---\nask: x\nmulti: true\nmulti: false\n---\n- A\n");
        assert_eq!(e.line, 4);
    }

    #[test]
    fn error_frontmatter_line_without_colon() {
        let e = err("---\nask: x\nmulti\n---\n- A\n");
        assert_eq!(e.line, 3);
    }

    #[test]
    fn error_bad_multi() {
        let e = err("---\nask: x\nmulti: yes\n---\n- A\n");
        assert_eq!(e.line, 3);
        assert!(e.message.contains("yes"), "{e}");
        assert_eq!(err("---\nask: x\nmulti: True\n---\n- A\n").line, 3);
    }

    #[test]
    fn error_no_options() {
        let e = err("---\nask: x\n---\n\n");
        assert_eq!(e.line, 3);
        assert!(e.message.contains("option"), "{e}");
    }

    #[test]
    fn error_stray_body_text() {
        let e = err("---\nask: x\n---\n- A\nhello\n");
        assert_eq!(e.line, 5);
        let e = err("---\nask: x\n---\n- A\n  hello\n");
        assert_eq!(e.line, 5);
        let e = err("---\nask: x\n---\n-A\n");
        assert_eq!(e.line, 4);
    }

    #[test]
    fn error_pro_before_option() {
        let e = err("---\nask: x\n---\n  + early\n- A\n");
        assert_eq!(e.line, 4);
    }

    #[test]
    fn error_empty_label() {
        assert_eq!(err("---\nask: x\n---\n- | sub\n").line, 4);
        assert_eq!(err("---\nask: x\n---\n- A\n- *\n").line, 5);
    }

    #[test]
    fn error_empty_slug() {
        let e = err("---\nask: x\n---\n- !!!\n");
        assert_eq!(e.line, 4);
        assert!(e.message.contains("empty id"), "{e}");
    }

    #[test]
    fn error_duplicate_id() {
        let e = err("---\nask: x\n---\n- Foo Bar\n- A\n- foo-bar\n");
        assert_eq!(e.line, 6);
        assert!(e.message.contains("foo-bar"), "{e}");
        assert!(e.message.contains("line 4"), "{e}");
    }

    #[test]
    fn error_display() {
        let e = ParseError::new(3, "boom");
        assert_eq!(e.to_string(), "line 3: boom");
    }
}

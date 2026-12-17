//! Renders the `ask` page: one self-contained HTML5 document.
//!
//! The cards are built here in Rust. The page script only reads the form and submits it.
//! The output is deterministic, so a golden file can pin it.

use std::fmt::Write as _;

use crate::question::{Choice, Question};

/// The switch of the color theme and the base colors. Both pages include it first.
pub(crate) const THEME_CSS: &str = include_str!("../assets/theme.css");
const CSS: &str = include_str!("../assets/page.css");
const BRIDGE_JS: &str = include_str!("../assets/bridge.js");
const JS: &str = include_str!("../assets/page.js");

/// Escapes text for HTML text and attribute values.
pub(crate) fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

// `write!` to a `String` cannot fail, so its result is dropped in this file.
fn card(out: &mut String, c: &Choice, kind: &str, checked: bool) {
    out.push_str("<label class=\"card\">");
    let checked = if checked { " checked" } else { "" };
    let _ = write!(
        out,
        "<input type=\"{kind}\" name=\"q1\" value=\"{}\"{checked}>",
        escape(&c.id)
    );
    let _ = write!(out, "<span class=\"label\">{}", escape(&c.label));
    if c.recommended {
        out.push_str("<span class=\"badge\">Recommended</span>");
    }
    out.push_str("</span>");
    if let Some(sub) = &c.subtitle {
        let _ = write!(out, "<span class=\"sub\">{}</span>", escape(sub));
    }
    if !c.pros.is_empty() || !c.cons.is_empty() {
        out.push_str("<ul class=\"pc\">");
        for p in &c.pros {
            let _ = write!(out, "<li class=\"pro\">{}</li>", escape(p));
        }
        for p in &c.cons {
            let _ = write!(out, "<li class=\"con\">{}</li>", escape(p));
        }
        out.push_str("</ul>");
    }
    out.push_str("</label>\n");
}

/// Builds a whole HTML document.
///
/// `main` is the body markup with its own `<main>` element. Each `js` part gets its own
/// `<script>` element, in order, so a later part sees the top-level names of an earlier one.
pub(crate) fn document(title: &str, css: &[&str], main: &str, js: &[&str]) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    let _ = writeln!(out, "<title>{}</title>", escape(title));
    out.push_str("<style>\n");
    for part in css {
        out.push_str(part);
    }
    out.push_str("</style>\n</head>\n<body>\n");
    out.push_str(main);
    for part in js {
        let _ = write!(out, "<script>\n{part}</script>\n");
    }
    out.push_str("</body>\n</html>\n");
    out
}

/// Renders the page for one question.
#[must_use]
pub fn render(q: &Question) -> String {
    let kind = if q.multi { "checkbox" } else { "radio" };
    let mut out = String::from("<main>\n");
    let _ = writeln!(out, "<h1>{}</h1>", escape(&q.ask));
    // Multi select preselects every recommended option. Single select preselects only the first.
    let first_recommended = q.options.iter().position(|c| c.recommended);
    for (idx, c) in q.options.iter().enumerate() {
        let checked = if q.multi {
            c.recommended
        } else {
            first_recommended == Some(idx)
        };
        card(&mut out, c, kind, checked);
    }
    out.push_str("<label class=\"note\" for=\"note\">Note (optional)</label>\n");
    out.push_str("<textarea id=\"note\" rows=\"3\"></textarea>\n");
    out.push_str("<button id=\"send\" type=\"button\" disabled>Send</button>\n");
    out.push_str("<div id=\"err\" role=\"alert\"></div>\n</main>\n");
    document(&q.ask, &[THEME_CSS, CSS], &out, &[BRIDGE_JS, JS])
}

#[cfg(test)]
mod tests {
    use super::escape;

    #[test]
    fn escapes_all_five() {
        assert_eq!(escape("&<>\"'"), "&amp;&lt;&gt;&quot;&#39;");
    }
}

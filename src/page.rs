//! Renders the `ask` page: one self-contained HTML5 document.
//!
//! The cards are built here in Rust. The page script only reads the form and submits it.
//! The output is deterministic, so a golden file can pin it.

use crate::question::{Choice, Question};

const CSS: &str = include_str!("../assets/page.css");
const JS: &str = include_str!("../assets/page.js");

/// Escapes text for HTML text and attribute values.
fn escape(s: &str) -> String {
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

fn card(out: &mut String, c: &Choice, kind: &str, checked: bool) {
    out.push_str("<label class=\"card\">");
    let checked = if checked { " checked" } else { "" };
    out.push_str(&format!(
        "<input type=\"{kind}\" name=\"q1\" value=\"{}\"{checked}>",
        escape(&c.id)
    ));
    out.push_str(&format!("<span class=\"label\">{}", escape(&c.label)));
    if c.recommended {
        out.push_str("<span class=\"badge\">Recommended</span>");
    }
    out.push_str("</span>");
    if let Some(sub) = &c.subtitle {
        out.push_str(&format!("<span class=\"sub\">{}</span>", escape(sub)));
    }
    if !c.pros.is_empty() || !c.cons.is_empty() {
        out.push_str("<ul class=\"pc\">");
        for p in &c.pros {
            out.push_str(&format!("<li class=\"pro\">{}</li>", escape(p)));
        }
        for p in &c.cons {
            out.push_str(&format!("<li class=\"con\">{}</li>", escape(p)));
        }
        out.push_str("</ul>");
    }
    out.push_str("</label>\n");
}

/// Renders the page for one question.
pub fn render(q: &Question) -> String {
    let kind = if q.multi { "checkbox" } else { "radio" };
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str(&format!("<title>{}</title>\n", escape(&q.ask)));
    out.push_str(&format!(
        "<style>\n{CSS}</style>\n</head>\n<body>\n<main>\n"
    ));
    out.push_str(&format!("<h1>{}</h1>\n", escape(&q.ask)));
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
    out.push_str(&format!("<script>\n{JS}</script>\n</body>\n</html>\n"));
    out
}

#[cfg(test)]
mod tests {
    use super::escape;

    #[test]
    fn escapes_all_five() {
        assert_eq!(escape("&<>\"'"), "&amp;&lt;&gt;&quot;&#39;");
    }
}

//! Renders the `ask` page: one self-contained HTML5 document.
//!
//! The cards are built here in Rust. The page script reads the form, counts the time down and
//! submits it. The output is deterministic, so a golden file can pin it.

use std::fmt::Write as _;

use crate::markdown;
use crate::question::{Choice, Question};

/// The color theme of both pages: the switch, the base colors and the theme menu.
const THEME_CSS: &str = include_str!("../assets/theme.css");
const CSS: &str = include_str!("../assets/page.css");
/// The terminal bridge, the panel fit and the theme menu of both pages.
const BRIDGE_JS: &str = include_str!("../assets/bridge.js");
const JS: &str = include_str!("../assets/page.js");

/// The icons of the time on both pages: the clock and the pause. The box takes no room.
pub(crate) const TIME_ICONS: &str = concat!(
    "<svg style=\"position:absolute;width:0;height:0\" aria-hidden=\"true\">\n",
    "<symbol id=\"i-clock\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" ",
    "stroke-width=\"1.75\" stroke-linecap=\"round\" stroke-linejoin=\"round\">",
    "<circle cx=\"12\" cy=\"12\" r=\"9\"/><polyline points=\"12 7 12 12 15 14\"/></symbol>",
    "<symbol id=\"i-pause\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" ",
    "stroke-width=\"1.75\" stroke-linecap=\"round\" stroke-linejoin=\"round\">",
    "<circle cx=\"12\" cy=\"12\" r=\"9\"/><line x1=\"10\" y1=\"9\" x2=\"10\" y2=\"15\"/>",
    "<line x1=\"14\" y1=\"9\" x2=\"14\" y2=\"15\"/></symbol>",
    "</svg>\n",
);

/// The time of both pages: a button that pauses the count. The page script shows it when a
/// terminal runs the page and the page has a time. The line under it tells how to go on.
pub(crate) const TIME: &str = concat!(
    "<button type=\"button\" id=\"countdown\" title=\"Pause or continue the time\" hidden>",
    "<svg aria-hidden=\"true\"><use href=\"#i-clock\"/></svg>",
    "<span id=\"countdown-text\"></span></button>",
);

/// The line that shows while the time is paused.
pub(crate) const PAUSED: &str =
    "<div id=\"paused\" hidden>Paused. Click the time to continue.</div>\n";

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
/// Writes the card of an option. `diagrams` counts the diagrams of the page.
fn card(out: &mut String, c: &Choice, input: &str, checked: bool, diagrams: &mut usize) {
    out.push_str("<label class=\"card\">");
    let checked = if checked { " checked" } else { "" };
    let _ = write!(out, "<input {input} value=\"{}\"{checked}>", escape(&c.id));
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
    if !c.pictures.is_empty() {
        out.push_str("<span class=\"pictures\">");
        for p in &c.pictures {
            let _ = write!(
                out,
                "<img src=\"{}\" alt=\"{}\">",
                escape(&p.address),
                escape(&p.alt)
            );
        }
        out.push_str("</span>");
    }
    if let Some(source) = &c.diagram {
        out.push_str(&markdown::diagram_plain(source, diagrams));
    }
    out.push_str("</label>\n");
}

/// Writes the context and the cards of a question. `name` is its key in the answer.
fn question(out: &mut String, q: &Question, name: &str, diagrams: &mut usize) {
    if !q.context.is_empty() {
        let html = markdown::render_plain(&q.context, diagrams);
        let _ = writeln!(out, "<div class=\"context\">{html}</div>");
    }
    let kind = if q.multi { "checkbox" } else { "radio" };
    let input = format!("type=\"{kind}\" name=\"{name}\"");
    // Multi select preselects every recommended option. Single select preselects only the first.
    let first_recommended = q.options.iter().position(|c| c.recommended);
    for (idx, c) in q.options.iter().enumerate() {
        let checked = if q.multi {
            c.recommended
        } else {
            first_recommended == Some(idx)
        };
        card(out, c, &input, checked, diagrams);
    }
}

/// Builds a whole HTML document.
///
/// `main` is the body markup with its own `<main>` element. The style starts with the shared
/// theme, then `css`. The bridge is in the head, so it sets the stored theme before the first
/// paint, and its top-level names are visible to the page script `js` at the end of the body.
pub(crate) fn document(title: &str, css: &str, main: &str, js: &str) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    let _ = writeln!(out, "<title>{}</title>", escape(title));
    let _ = write!(
        out,
        "<style>\n{THEME_CSS}{css}</style>\n<script>\n{BRIDGE_JS}</script>\n</head>\n<body>\n"
    );
    out.push_str(main);
    let _ = write!(out, "<script>\n{js}</script>\n</body>\n</html>\n");
    out
}

/// Renders the page for the questions of a file.
///
/// The inputs of the questions have the names `q1`, `q2` and so on. With several questions
/// each one is a section of its own.
///
/// `timeout_secs` goes to the page as `data-timeout`: the page counts down from it, starts
/// again at each typed change of the note, and sends the answer with `"timeout":true` at the
/// end. With several questions a selection starts it again too.
/// `kept` is the JSON of the answer of the last round (`{"q1":[...],"note":"..."}`): the
/// page fills it in again.
#[must_use]
pub fn render(questions: &[Question], timeout_secs: u64, kept: Option<&str>) -> String {
    let mut out = format!("<main data-timeout=\"{timeout_secs}\"");
    if let Some(k) = kept {
        let _ = write!(out, " data-kept=\"{}\"", escape(k));
    }
    out.push_str(">\n");
    out.push_str(TIME_ICONS);
    let _ = writeln!(out, "<header class=\"hl\">{TIME}</header>");
    out.push_str(PAUSED);
    let mut diagrams = 0;
    let count = questions.len();
    for (n, q) in (1..).zip(questions) {
        let ask = escape(&q.ask);
        if count == 1 {
            let _ = writeln!(out, "<h1>{ask}</h1>");
        } else {
            let _ = writeln!(
                out,
                "<section class=\"question\" aria-labelledby=\"ask{n}\">\n\
                 <p class=\"step\">Question {n} of {count}</p>\n<h1 id=\"ask{n}\">{ask}</h1>"
            );
        }
        question(&mut out, q, &format!("q{n}"), &mut diagrams);
        if count > 1 {
            out.push_str("</section>\n");
        }
    }
    out.push_str("<label class=\"note\" for=\"note\">Note (optional)</label>\n");
    out.push_str("<textarea id=\"note\" rows=\"3\"></textarea>\n");
    out.push_str("<button id=\"send\" type=\"button\" disabled>Send</button>\n");
    out.push_str("<div id=\"err\" role=\"alert\"></div>\n</main>\n");
    let title = questions.first().map_or("", |q| &q.ask);
    document(title, CSS, &out, JS)
}

#[cfg(test)]
mod tests {
    use super::escape;

    #[test]
    fn escapes_all_five() {
        assert_eq!(escape("&<>\"'"), "&amp;&lt;&gt;&quot;&#39;");
    }
}

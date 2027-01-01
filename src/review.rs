//! Renders the page of the review. The page gets the plan from the server (see [`crate::live`]), and its
//! script (`assets/live.js`) shows the fields and the messages.

use crate::page::{document, escape};

const CSS: &str = include_str!("../assets/review.css");
const JS: &str = concat!(
    include_str!("../assets/blocks.js"),
    include_str!("../assets/live.js")
);

/// The icons of the page, used as `<svg><use href="#i-..."/></svg>`. The symbols carry the
/// stroke and fill, so a use needs no attributes. The box takes no room.
const ICONS: &str = concat!(
    "<svg style=\"position:absolute;width:0;height:0\" aria-hidden=\"true\">",
    "<symbol id=\"i-dots\" viewBox=\"0 0 24 24\" fill=\"currentColor\">",
    "<circle cx=\"6\" cy=\"12\" r=\"1.8\"/><circle cx=\"12\" cy=\"12\" r=\"1.8\"/>",
    "<circle cx=\"18\" cy=\"12\" r=\"1.8\"/></symbol>",
    "<symbol id=\"i-file\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" ",
    "stroke-width=\"1.75\" stroke-linecap=\"round\" stroke-linejoin=\"round\">",
    "<path d=\"M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z\"/>",
    "<polyline points=\"14 2 14 8 20 8\"/><polyline points=\"9 15 11 17 15 13\"/></symbol>",
    "</svg>\n",
);

/// Renders the page of a review without the plan.
#[must_use]
pub fn render(title: &str) -> String {
    let main = format!(
        concat!(
            "<main id=\"live\">\n{}",
            "<header class=\"top-bar\"><span class=\"tl\">",
            "<svg aria-hidden=\"true\"><use href=\"#i-file\"/></svg>",
            "<span class=\"tt\">{}</span></span><span class=\"tr\">",
            "<label class=\"tl\" id=\"preview-label\" hidden>",
            "<input type=\"checkbox\" id=\"preview\" aria-controls=\"clean doc\">Preview</label>",
            "<span id=\"agent\" role=\"status\"></span>",
            "<button id=\"approve\" type=\"button\" title=\"Approve the plan (⌘↵)\">Approve</button>",
            "<span id=\"theme\"></span></span></header>\n",
            "<div id=\"say\" role=\"alert\" hidden></div>\n",
            "<div id=\"doc\"></div>\n<div id=\"clean\"></div>\n</main>\n"
        ),
        ICONS,
        escape(title)
    );
    document(title, CSS, &main, JS)
}

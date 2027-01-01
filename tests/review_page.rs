//! Tests of the page of a review.
//!
//! The page scripts run in `page_harness.js` and `live_page.js`. They need Node.js in PATH: the tests
//! fail without it. The markup is checked here.

mod common;

use std::path::PathBuf;
use std::process::Command;

use nitpickrs::markdown::discussion;
use nitpickrs::review::render;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Runs a script of the tests with the assets.
fn run_script(name: &str) {
    let out = Command::new("node")
        .arg(root().join("tests").join(name))
        .arg(root().join("assets"))
        .output()
        .unwrap_or_else(|e| {
            panic!(
                "Node.js not found: cannot start `node` ({e}); \
                 the page checks need it in PATH"
            )
        });
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_pick_opens_the_right_block_and_the_theme_menu_works() {
    run_script("page_harness.js");
}

#[test]
fn the_script_of_the_page_keeps_the_fields_and_sends_the_messages() {
    run_script("live_page.js");
}

#[test]
fn page_script_test_fails_without_node() {
    common::assert_fails_without_node("a_pick_opens_the_right_block_and_the_theme_menu_works");
}

#[test]
fn the_page_has_a_top_bar_and_no_note_list_and_no_countdown() {
    let html = render("Plan <b>&\"x\"");
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("<title>Plan &lt;b&gt;&amp;&quot;x&quot;</title>"));
    assert!(!html.contains("<b>&"), "the title is escaped");
    let bar = html.find("<header class=\"top-bar\">").expect("top bar");
    let end = html.find("</header>").expect("end of the top bar");
    let top = &html[bar..end];
    assert!(top.contains("<use href=\"#i-file\"/>"));
    assert!(top.contains("<span class=\"tt\">Plan &lt;b&gt;&amp;&quot;x&quot;</span>"));
    assert!(top.contains("<button id=\"approve\" type=\"button\""));
    // The slot of the theme menu is the last item on the right. The bridge fills it.
    assert!(top.ends_with("<span id=\"theme\"></span></span>"));
    assert!(html[end..].contains("<div id=\"doc\"></div>"));
    for id in ["countdown", "queue", "send", "card"] {
        assert!(!html.contains(&format!("id=\"{id}\"")), "{id}");
    }
    // The bridge runs in the head, before the scripts of the page.
    let head = html.find("</head>").expect("end of head");
    let at = |part: &str| html.find(part).expect(part);
    assert!(at("const nitpick") < head);
    assert!(head < at("const blocks") && at("const blocks") < at("const talks"));
}

#[test]
fn the_icons_are_symbols_of_the_page() {
    let html = render("Plan");
    for id in ["dots", "file"] {
        let symbol = format!("<symbol id=\"i-{id}\" viewBox=\"0 0 24 24\"");
        assert_eq!(html.matches(&symbol).count(), 1, "symbol {id}");
    }
    assert_eq!(html.matches("<symbol ").count(), 2);
    // The marker button of a section uses a symbol.
    let plan = discussion::review("## A\n").unwrap();
    assert!(plan.document.html.contains("<use href=\"#i-dots\"/>"));
}

#[test]
fn the_page_has_no_style_of_the_ask_page_and_no_external_resource() {
    let html = render("Plan");
    // The page follows the system theme like ask, but has no style of the ask page.
    assert!(html.contains("[data-theme=light]{color-scheme:light}"));
    assert!(html.contains("color-scheme:light dark"));
    assert!(!html.contains(".card{"));
    // The marker class of the script has a rule in the style: the line of the section.
    assert!(html.contains(".block:has(.noted)::before{"));
    assert_eq!(html.matches("<style>").count(), 1);
    assert_eq!(
        html.matches("<script>").count(),
        2,
        "the bridge and the page"
    );
    for needle in [
        "http://",
        "https://",
        "src=",
        "url(",
        "@import",
        "<link",
        "<iframe",
        "@keyframes",
        "transition:",
    ] {
        assert!(!html.contains(needle), "{needle}");
    }
}

#[test]
fn a_discussion_is_escaped() {
    let evil = "<img src=x onerror=alert(1)>\"&'";
    let src = format!("<!-- nitpickrs:open -->\n> 💬 {evil}\n<!-- /nitpickrs -->");
    let html = discussion::review(&src).unwrap().document.html;
    assert!(!html.contains("<img"));
    assert!(html.contains("💬 &lt;img src=x onerror=alert(1)&gt;&quot;&amp;&#39;"));
}

/// The size of these assets together.
fn size(names: &[&str]) -> usize {
    names
        .iter()
        .map(|n| {
            std::fs::read(root().join("assets").join(n))
                .expect("read asset")
                .len()
        })
        .sum()
}

#[test]
fn styles_and_scripts_stay_small() {
    let review = [
        "theme.css",
        "bridge.js",
        "blocks.js",
        "review.css",
        "live.js",
    ];
    // Each asset belongs to a page with a limit. The limit of the `ask` page is in `page.rs`.
    for entry in std::fs::read_dir(root().join("assets")).expect("assets") {
        let name = entry.expect("asset").file_name();
        let name = name.to_string_lossy();
        assert!(
            review.contains(&&*name) || ["page.js", "page.css"].contains(&&*name),
            "{name} has no limit"
        );
    }
    let size = size(&review);
    assert!(size <= 33_000, "the page of a review: {size} bytes");
}

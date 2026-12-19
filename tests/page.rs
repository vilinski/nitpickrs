//! Tests of the rendered `ask` page.

use std::path::PathBuf;

use nitpickrs::page::render;
use nitpickrs::question::parse;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn page_of(fixture: &str) -> String {
    let src = std::fs::read_to_string(dir().join("fixtures").join(fixture)).unwrap();
    render(&parse(&src).unwrap(), 90, None)
}

#[test]
fn ask_matches_golden() {
    let html = page_of("ask.md");
    let golden = dir().join("golden/ask.html");
    if std::env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
        std::fs::write(&golden, &html).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&golden).unwrap();
    assert_eq!(html, expected, "run with UPDATE_GOLDEN=1 to update");
}

#[test]
fn single_renders_radios() {
    let html = page_of("ask.md");
    assert!(html.contains("type=\"radio\""));
    assert!(!html.contains("type=\"checkbox\""));
    assert!(html.contains("name=\"q1\" value=\"redis\""));
    assert!(html.contains("value=\"redis\" checked>"));
    assert!(html.contains("value=\"postgres-table\">"));
    assert!(html.contains("Recommended"));
    assert!(html.contains("Note (optional)"));
}

#[test]
fn single_preselects_first_recommended_only() {
    let html = page_of("two-recommended.md");
    assert!(html.contains("value=\"alpha\" checked>"));
    assert!(html.contains("value=\"beta\">"));
    assert!(html.contains("value=\"gamma\">"));
    assert_eq!(html.matches(" checked>").count(), 1);
}

#[test]
fn multi_preselects_all_recommended() {
    let html = page_of("multi-recommended.md");
    assert!(html.contains("value=\"lint\" checked>"));
    assert!(html.contains("value=\"tests\" checked>"));
    assert!(html.contains("value=\"format\">"));
}

#[test]
fn no_recommended_preselects_nothing() {
    let html = page_of("escape.md");
    assert!(!html.contains(" checked>"));
}

#[test]
fn cyrillic_ids_in_page() {
    let html = page_of("cyrillic.md");
    assert!(html.contains("name=\"q1\" value=\"ревью-плана\""));
    assert!(html.contains("Ревью плана"));
}

#[test]
fn multi_renders_checkboxes() {
    let html = page_of("multi.md");
    assert!(html.contains("type=\"checkbox\""));
    assert!(!html.contains("type=\"radio\""));
}

#[test]
fn text_is_escaped() {
    let html = page_of("escape.md");
    assert!(html.contains("&lt;b&gt;&amp;&quot;x&quot;"));
    assert!(!html.contains("<b>"));
    assert!(!html.contains("<i>"));
    assert!(html.contains("sub &lt;i&gt;&#39;y&#39;"));
    assert!(html.contains("p &lt;1&gt;"));
    assert!(html.contains("c &amp;2"));
    assert!(html.contains("<h1>Pick &lt;one&gt; &amp; &quot;go&quot;</h1>"));
}

#[test]
fn page_has_no_external_url() {
    for f in ["ask.md", "multi.md", "escape.md"] {
        let html = page_of(f);
        assert!(!html.contains("http://"), "{f}");
        assert!(!html.contains("https://"), "{f}");
    }
}

#[test]
fn page_resizes_panel_to_content() {
    let html = page_of("ask.md");
    assert!(html.contains("session.overlay.resize"));
    assert!(html.contains("{ args: { height:"));
    // The page zoom comes from the tree reply, on every run. It is one value for all HTML
    // overlays, so the first valid entry counts and no title match is made.
    assert!(html.contains("host.request(\"tree\")"));
    assert!(html.contains("htmlOverlays"));
    assert!(html.contains("o.zoom > 0"));
    assert!(!html.contains("isOwn"));
    assert!(!html.contains("document.title"));
    assert!(html.contains("getBoundingClientRect().height * zoom"));
    // A zoom change can change the viewport without a body height change.
    assert!(html.contains("on(window, \"resize\", fit)"));
}

#[test]
fn page_has_the_time_chip_in_a_header_line() {
    let html = page_of("ask.md");
    // A first page has no kept answer.
    assert!(html.contains("<main data-timeout=\"90\">"));
    let header = &html[html.find("<header class=\"hl\">").expect("header line")..];
    let header = &header[..header.find("</header>").expect("end of header")];
    assert!(header.contains("id=\"countdown\""));
    assert!(header.contains("id=\"countdown-text\""));
    // The paused line comes after the header line and before the question.
    let paused = html
        .find("<div id=\"paused\" hidden>")
        .expect("paused line");
    assert!(html.find("</header>").unwrap() < paused);
    assert!(paused < html.find("<h1>").unwrap());
    assert!(html.contains("Paused. Click the time to continue."));
}

#[test]
fn page_keeps_the_answer_of_the_last_round_escaped() {
    let src = std::fs::read_to_string(dir().join("fixtures/ask.md")).unwrap();
    let kept = r#"{"note":"a \"b\" <c> & 'd'","q1":["redis"]}"#;
    let html = render(&parse(&src).unwrap(), 90, Some(kept));
    assert!(html.contains(
        "data-kept=\"{&quot;note&quot;:&quot;a \\&quot;b\\&quot; &lt;c&gt; &amp; &#39;d&#39;&quot;,\
         &quot;q1&quot;:[&quot;redis&quot;]}\""
    ));
    assert!(!html.contains("<c>"));
}

#[test]
fn page_follows_the_system_theme_with_the_shared_switch() {
    let html = page_of("ask.md");
    let theme = include_str!("../assets/theme.css");
    assert!(
        html.contains(theme.trim_end()),
        "the page includes theme.css"
    );
    assert!(html.contains("color-scheme:light dark"));
    assert!(html.contains("[data-theme=dark]{color-scheme:dark}"));
    // theme.css comes first, so page.css can add to it.
    let at_theme = html.find("color-scheme:light dark").unwrap();
    let at_card = html.find("--card:").unwrap();
    assert!(at_theme < at_card);
}

#[test]
fn page_has_the_theme_menu_and_sets_the_stored_theme_in_the_head() {
    let html = page_of("ask.md");
    let head = &html[..html.find("</head>").expect("end of head")];
    // The bridge runs in the head, so the stored theme applies before the first paint.
    assert!(head.contains("const nitpick"));
    assert!(head.contains("localStorage.getItem(KEY)"));
    assert!(head.contains("const KEY = \"nitpickrs.theme\";"));
    // The page script stays at the end of the body.
    assert!(html.find("<body>").unwrap() < html.rfind("<script>").unwrap());
    // The menu: a gear button and 3 radio items.
    for needle in [
        "role: \"menu\"",
        "role: \"menuitemradio\"",
        "\"aria-haspopup\": \"menu\"",
        "[\"System\", \"Light\", \"Dark\"]",
    ] {
        assert!(head.contains(needle), "{needle}");
    }
    // The ask page has no slot, so the box of the menu goes to the top right corner.
    assert!(!html.contains("id=\"theme\""));
    assert!(html.contains("body>#theme{position:fixed;top:10px;right:10px"));
    assert_eq!(html.matches("<script>").count(), 2);
}

#[test]
fn page_closes_on_escape() {
    let html = page_of("ask.md");
    assert!(html.contains("session.overlay.close"));
    assert!(html.contains("\"Escape\""));
    assert!(html.contains("Close failed: "));
}

#[test]
fn assets_stay_small() {
    // The files that one page includes. Each page has its own list.
    let pages: [(&str, &[&str]); 1] = [("ask", &["theme.css", "page.css", "bridge.js", "page.js"])];
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    for (page, files) in pages {
        let total: u64 = files
            .iter()
            .map(|f| std::fs::metadata(root.join(f)).unwrap().len())
            .sum();
        assert!(
            total <= 15_000,
            "assets of the {page} page are {total} bytes"
        );
    }
}

#[test]
fn chip_click_never_adds_or_resets_time() {
    scenario::run("ask: the chip");
}

#[test]
fn pause_stops_the_time_and_shows_the_paused_line() {
    scenario::run("ask: pause keeps");
}

#[test]
fn a_change_restarts_the_time() {
    scenario::run("ask: typing|ask: a restart");
}

#[path = "common/scenario.rs"]
mod scenario;

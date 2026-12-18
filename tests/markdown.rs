//! Tests for the markdown renderer of the plan review.

use nitpickrs::markdown::{Block, Document, QUOTE_CHARS, render};

const FIXTURE: &str = include_str!("fixtures/review.md");

fn ats(doc: &Document) -> Vec<&str> {
    doc.blocks.iter().map(|b| b.at.as_str()).collect()
}

fn block<'a>(doc: &'a Document, at: &str) -> &'a Block {
    doc.blocks
        .iter()
        .find(|b| b.at == at)
        .unwrap_or_else(|| panic!("no block {at} in {:?}", ats(doc)))
}

/// The HTML directly after the position for the notes of a block.
fn after<'a>(doc: &'a Document, at: &str) -> &'a str {
    &doc.html[block(doc, at).notes_at..]
}

#[test]
fn fixture_has_every_address_in_order() {
    let doc = render(FIXTURE);
    assert_eq!(
        ats(&doc),
        [
            "code1",
            "p1",
            "h1:Plan",
            "h1:Plan/p1",
            "h2:Rollout",
            "h2:Rollout/p1",
            "h2:Rollout/li1",
            "h2:Rollout/li2",
            "h2:Rollout/li3",
            "h2:Rollout/code1",
            "h2:Rollout/li4",
            "h2:Rollout/li5",
            "h2:Rollout/li6",
            "h2:Rollout/li7",
            "h2:Rollout/li8",
            "h2:Rollout/tr1",
            "h2:Rollout/tr2",
            "h2:Rollout/tr3",
            "h2:Rollout/quote1",
            "h2:Rollout/diagram1",
            "h2:Rollout/diagram1/node:A",
            "h2:Rollout/diagram1/node:B",
            "h2:Rollout/diagram1/edge:A->B",
            "h2:Rollout/code2",
            "h2:Rollout/p2",
            "h2:Rollout#2",
            "h2:Rollout#2/p1",
            "h2:Rollout#3",
            "h2:Rollout#3/p1",
            "h2:Rollout#2#2",
            "h2:Rollout#2#2/p1",
            "h2:Rollout#4",
            "h2:Rollout#4/p1",
            "h2:Ревью плана",
            "h2:Ревью плана/p1",
            "h3:Safety",
            "h3:Safety/p1",
        ]
    );
}

#[test]
fn fixture_texts() {
    let doc = render(FIXTURE);
    let text = |at: &str| block(&doc, at).text.as_str();
    assert_eq!(text("code1"), "title: Plan owner: team");
    assert_eq!(text("p1"), "Intro before the first heading.");
    assert_eq!(text("h1:Plan"), "Plan");
    assert_eq!(
        text("h1:Plan/p1"),
        "Overview of the plan, with inline code, strong and emphasis."
    );
    assert_eq!(
        text("h2:Rollout/p1"),
        "First step: switch DNS. Second line of the same paragraph."
    );
    assert_eq!(text("h2:Rollout/li1"), "Prepare");
    assert_eq!(text("h2:Rollout/li3"), "Lower the TTL");
    assert_eq!(text("h2:Rollout/code1"), "dig example.com");
    assert_eq!(text("h2:Rollout/li5"), "[ ] open task");
    assert_eq!(text("h2:Rollout/li6"), "[x] done task");
    assert_eq!(text("h2:Rollout/li7"), "First");
    assert_eq!(text("h2:Rollout/tr1"), "Name Count Note");
    assert_eq!(text("h2:Rollout/tr3"), "b 2 y");
    assert_eq!(
        text("h2:Rollout/quote1"),
        "Quoted text item in a quote second item"
    );
    assert_eq!(text("h2:Rollout/diagram1"), "graph TD A --> B");
    assert_eq!(text("h2:Rollout/diagram1/node:A"), "A");
    assert_eq!(text("h2:Rollout/diagram1/edge:A->B"), "A -> B");
    assert_eq!(text("h2:Rollout/code2"), "indented code");
    assert_eq!(text("h2:Rollout/p2"), "<div>raw block</div>");
    assert_eq!(text("h3:Safety/p1"), "Plain link and bad.");
}

#[test]
fn fixture_html_of_every_block_kind() {
    let html = render(FIXTURE).html;
    for expected in [
        // metadata block, shown as code
        "<pre data-at=\"code1\" data-q=\"title: Plan owner: team\" tabindex=\"0\"><code><span class=\"code-line\">title: Plan\n</span><span class=\"code-line\">owner: team\n</span></code></pre>",
        "<p data-at=\"p1\" data-q=\"Intro before the first heading.\" tabindex=\"0\">Intro before the first heading.</p>",
        "<h1 data-at=\"h1:Plan\" data-q=\"Plan\" tabindex=\"0\">Plan</h1>",
        "<h3 data-at=\"h3:Safety\" data-q=\"Safety\" tabindex=\"0\">Safety</h3>",
        "<li data-at=\"h2:Rollout/li4\" data-q=\"Switch\" tabindex=\"0\">Switch</li>",
        "<ol><li data-at=\"h2:Rollout/li7\"",
        "<blockquote data-at=\"h2:Rollout/quote1\" data-q=\"Quoted text item in a quote second item\" tabindex=\"0\"><p>Quoted text</p><ul><li>item in a quote</li><li>second item</li></ul></blockquote>",
        // a mermaid block is a diagram with an inline SVG
        "<div class=\"code-block diagram-block\" data-at=\"h2:Rollout/diagram1\" data-q=\"graph TD A --&gt; B\" tabindex=\"0\"><span class=\"diagram-lang\">mermaid</span><svg ",
        "<g class=\"edge\" data-at=\"h2:Rollout/diagram1/edge:A-&gt;B\" data-q=\"A -&gt; B\">",
        "<g class=\"node\" data-at=\"h2:Rollout/diagram1/node:A\" data-q=\"A\">",
        "<pre data-at=\"h2:Rollout/code2\" data-q=\"indented code\" tabindex=\"0\"><code><span class=\"code-line\">indented code\n</span></code></pre>",
        "<p class=\"raw\" data-at=\"h2:Rollout/p2\" data-q=\"&lt;div&gt;raw block&lt;/div&gt;\" tabindex=\"0\">&lt;div&gt;raw block&lt;/div&gt;",
        "<code>inline code</code>, <strong>strong</strong> and <em>emphasis</em>",
        "<a href=\"https://example.com/a?b=1&amp;c=2\">link</a> and bad.",
    ] {
        assert!(html.contains(expected), "missing {expected:?} in {html}");
    }
}

#[test]
fn task_items_show_a_read_only_checkbox_and_no_marker_text() {
    let doc = render(FIXTURE);
    for (at, checked, text) in [
        ("h2:Rollout/li5", false, "open task"),
        ("h2:Rollout/li6", true, "done task"),
    ] {
        let tail = &doc.html[doc.html.find(&format!("data-at=\"{at}\"")).expect(at)..];
        let item = &tail[..tail.find("</li>").expect("end of the item")];
        let start = item.find('>').expect("end of the start tag") + 1;
        let body = &item[start..];
        assert_eq!(
            body,
            format!(
                "<span class=\"task\" role=\"checkbox\" aria-checked=\"{checked}\" \
                 aria-readonly=\"true\"></span>{text}"
            ),
            "{at}"
        );
        assert!(
            !body.contains("[ ]") && !body.contains("[x]"),
            "{at}: {body}"
        );
        // The box only shows the state: no input, no tabindex and no click action.
        assert!(
            !item.contains("<input") && !body.contains("tabindex"),
            "{at}"
        );
    }
}

#[test]
fn table_with_alignment_row() {
    let doc = render("| A | B | C | D |\n|:--|:-:|--:|---|\n| 1 | 2 | 3 | 4 |\n");
    assert_eq!(ats(&doc), ["tr1", "tr2"]);
    assert_eq!(doc.blocks[0].text, "A B C D");
    assert_eq!(doc.blocks[1].text, "1 2 3 4");
    assert!(doc.html.contains(
        "<thead><tr data-at=\"tr1\" data-q=\"A B C D\" tabindex=\"0\"><th class=\"left\">A</th><th class=\"center\">B</th><th class=\"right\">C</th><th>D</th></tr></thead>"
    ));
    assert!(doc.html.contains(
        "<tbody><tr data-at=\"tr2\" data-q=\"1 2 3 4\" tabindex=\"0\"><td class=\"left\">1</td><td class=\"center\">2</td><td class=\"right\">3</td><td>4</td></tr></tbody></table>"
    ));
}

#[test]
fn rows_of_two_tables_below_one_heading_count_on() {
    let doc = render("# T\n\n| A |\n|---|\n| 1 |\n\ntext\n\n| B |\n|---|\n| 2 |\n");
    let expected = "h1:T|h1:T/tr1|h1:T/tr2|h1:T/p1|h1:T/tr3|h1:T/tr4";
    assert_eq!(ats(&doc).join("|"), expected);
}

#[test]
fn blocks_before_the_first_heading() {
    let doc = render("one\n\ntwo\n\n- item\n\n> quote\n\n```\ncode\n```\n\n# Head\n\nthree\n");
    assert_eq!(
        ats(&doc).join("|"),
        "p1|p2|li1|quote1|code1|h1:Head|h1:Head/p1"
    );
}

#[test]
fn counters_start_again_below_each_heading() {
    let doc = render("# A\n\nx\n\ny\n\n# B\n\nz\n");
    assert_eq!(ats(&doc), ["h1:A", "h1:A/p1", "h1:A/p2", "h1:B", "h1:B/p1"]);
}

#[test]
fn heading_levels_make_different_addresses() {
    let doc = render("# A\n\n## A\n\n### A\n");
    assert_eq!(ats(&doc), ["h1:A", "h2:A", "h3:A"]);
}

#[test]
fn repeated_headings_get_a_number() {
    let doc = render("## Rollout\n\na\n\n## Rollout\n\nb\n\n## Rollout\n\nc\n");
    let expected =
        "h2:Rollout|h2:Rollout/p1|h2:Rollout#2|h2:Rollout#2/p1|h2:Rollout#3|h2:Rollout#3/p1";
    assert_eq!(ats(&doc).join("|"), expected);
}

#[test]
fn number_is_raised_until_the_address_is_free() {
    // A heading can have the text `Rollout#2` itself.
    let doc = render("## Rollout\n\n## Rollout#2\n\n## Rollout\n\n## Rollout\n");
    assert_eq!(
        ats(&doc),
        ["h2:Rollout", "h2:Rollout#2", "h2:Rollout#3", "h2:Rollout#4"]
    );
    // The literal heading comes after the repeated one.
    let doc = render("## Rollout\n\n## Rollout\n\n## Rollout#2\n");
    assert_eq!(ats(&doc), ["h2:Rollout", "h2:Rollout#2", "h2:Rollout#2#2"]);
}

#[test]
fn heading_text_is_used_as_it_is() {
    let doc = render("## Plan A/B #1\n\ntext\n");
    assert_eq!(ats(&doc), ["h2:Plan A/B #1", "h2:Plan A/B #1/p1"]);
    let doc = render("## *Bold* and `code`\n");
    assert_eq!(ats(&doc), ["h2:Bold and code"]);
}

#[test]
fn quote_character_in_a_heading_is_escaped() {
    let doc = render("## Say \"hi\" & 'bye'\n\ntext\n");
    assert_eq!(doc.blocks[0].at, "h2:Say \"hi\" & 'bye'");
    assert!(doc.html.contains(
        "<h2 data-at=\"h2:Say &quot;hi&quot; &amp; &#39;bye&#39;\" data-q=\"Say &quot;hi&quot; &amp; &#39;bye&#39;\" tabindex=\"0\">"
    ));
    assert!(
        doc.html
            .contains("data-at=\"h2:Say &quot;hi&quot; &amp; &#39;bye&#39;/p1\"")
    );
}

#[test]
fn nested_lists_and_code_in_a_list_item() {
    let src =
        "# H\n\n- outer\n  - inner one\n  - inner two\n\n    ```\n    code\n    ```\n- next\n";
    let doc = render(src);
    assert_eq!(
        ats(&doc).join("|"),
        "h1:H|h1:H/li1|h1:H/li2|h1:H/li3|h1:H/code1|h1:H/li4"
    );
    // The text of the outer item has nothing of the nested blocks.
    assert_eq!(block(&doc, "h1:H/li1").text, "outer");
    assert_eq!(block(&doc, "h1:H/li3").text, "inner two");
    assert_eq!(block(&doc, "h1:H/code1").text, "code");
}

#[test]
fn table_and_quote_in_a_list_item_are_blocks() {
    let src = "- item\n\n  | A |\n  |---|\n  | 1 |\n\n  > quoted\n";
    let doc = render(src);
    assert_eq!(ats(&doc), ["li1", "tr1", "tr2", "quote1"]);
    assert_eq!(block(&doc, "li1").text, "item");
    assert_eq!(block(&doc, "quote1").text, "quoted");
}

#[test]
fn paragraphs_and_headings_in_a_list_item_belong_to_the_item() {
    let doc = render(
        "# Top\n\n- first\n\n  second paragraph\n\n  ## Inner heading\n\n  third\n\nafter\n",
    );
    assert_eq!(ats(&doc), ["h1:Top", "h1:Top/li1", "h1:Top/p1"]);
    assert_eq!(
        block(&doc, "h1:Top/li1").text,
        "first second paragraph Inner heading third"
    );
}

#[test]
fn block_quote_is_one_block() {
    let doc = render(
        "> a\n>\n> # inner heading\n>\n> - item\n>\n> ```\n> code\n> ```\n>\n> > nested\n\nnext\n",
    );
    assert_eq!(ats(&doc), ["quote1", "p1"]);
    assert_eq!(doc.blocks[0].text, "a inner heading item code nested");
    assert_eq!(doc.html.matches("data-at=").count(), 2);
}

#[test]
fn text_rules() {
    let doc = render(
        "line one\nline two  \nline three\n\n- [ ] todo\n- [x] done\n\n| A | B |\n|---|---|\n| `c` | d |\n",
    );
    assert_eq!(doc.blocks[0].text, "line one line two line three");
    assert!(doc.html.contains("line two<br>line three"));
    assert_eq!(doc.blocks[1].text, "[ ] todo");
    assert_eq!(doc.blocks[2].text, "[x] done");
    assert_eq!(doc.blocks[4].text, "c d");
    let doc = render("~~gone~~   and\u{a0} spaced\t\ttext\n");
    assert_eq!(doc.blocks[0].text, "gone and spaced text");
    assert!(doc.html.contains("<del>gone</del>"));
}

#[test]
fn cyrillic_text_is_cut_at_80_characters() {
    let text = "ы".repeat(100);
    let doc = render(&format!("## Заголовок\n\n{text}\n"));
    assert_eq!(QUOTE_CHARS, 80);
    assert_eq!(doc.blocks[1].text, text);
    let cut = "ы".repeat(80);
    assert!(doc.html.contains(&format!("data-q=\"{cut}\"")));
    assert!(!doc.html.contains(&format!("data-q=\"{cut}ы")));
    // 80 characters are 160 bytes: a cut at 80 bytes would fall in the middle of a character.
    assert!(doc.html.contains("data-at=\"h2:Заголовок/p1\""));
}

#[test]
fn quote_is_trimmed_at_the_end_after_the_cut() {
    let src = format!("{} {}\n", "a".repeat(79), "bbb");
    let doc = render(&src);
    assert!(doc.html.contains(&format!("data-q=\"{}\"", "a".repeat(79))));
    assert_eq!(doc.blocks[0].text.len(), 83);
}

#[test]
fn block_without_text_has_no_quote() {
    let doc = render("#\n\n---\n\n```\n```\n");
    assert_eq!(ats(&doc), ["h1:", "h1:/code1"]);
    assert!(
        doc.html
            .contains("<h1 data-at=\"h1:\" tabindex=\"0\"></h1>")
    );
    assert!(
        doc.html
            .contains("<pre data-at=\"h1:/code1\" tabindex=\"0\"><code></code></pre>")
    );
    assert!(doc.html.contains("<hr>"));
}

#[test]
fn empty_source_gives_an_empty_document() {
    let doc = render("");
    assert_eq!(doc.html, "");
    assert_eq!(doc.blocks, Vec::<Block>::new());
}

#[test]
fn notes_at_for_paragraph_heading_quote_and_code() {
    let doc = render("# H\n\ntext\n\n> q\n\n```\nc\n```\n\nlast\n");
    assert!(doc.html[..block(&doc, "h1:H").notes_at].ends_with("</h1>"));
    assert!(after(&doc, "h1:H").starts_with("<p data-at=\"h1:H/p1\""));
    assert!(after(&doc, "h1:H/p1").starts_with("<blockquote"));
    assert!(after(&doc, "h1:H/quote1").starts_with("<pre"));
    assert!(after(&doc, "h1:H/code1").starts_with("<p data-at=\"h1:H/p2\""));
    assert_eq!(after(&doc, "h1:H/p2"), "</section>");
    assert!(doc.html[..doc.blocks[1].notes_at].ends_with("text</p>"));
}

#[test]
fn notes_at_for_a_list_item_without_a_nested_list() {
    let doc = render("- one\n- two\n");
    assert!(after(&doc, "li1").starts_with("</li><li"));
    assert!(doc.html[..doc.blocks[0].notes_at].ends_with(">one"));
    assert_eq!(after(&doc, "li2"), "</li></ul></section>");
}

#[test]
fn notes_at_for_a_list_item_with_a_nested_list() {
    let doc = render("- outer\n  - inner\n- next\n");
    let outer = block(&doc, "li1").notes_at;
    assert!(doc.html[..outer].ends_with(">outer"));
    assert!(doc.html[outer..].starts_with("<ul><li data-at=\"li2\""));
    assert_eq!(
        after(&doc, "li2"),
        "</li></ul></li><li data-at=\"li3\" data-q=\"next\" tabindex=\"0\">next</li></ul></section>"
    );
}

#[test]
fn notes_at_of_a_loose_item_is_before_the_nested_list() {
    let doc = render("- outer\n\n  more\n\n  - inner\n");
    let outer = block(&doc, "li1").notes_at;
    assert!(doc.html[..outer].ends_with("<p>more</p>"));
    assert!(doc.html[outer..].starts_with("<ul>"));
}

#[test]
fn notes_at_of_a_list_item_with_code_is_before_its_end() {
    let doc = render("- item\n\n  ```\n  c\n  ```\n");
    assert_eq!(after(&doc, "li1"), "</li></ul></section>");
    assert_eq!(after(&doc, "code1"), "</li></ul></section>");
    assert!(doc.html[..block(&doc, "code1").notes_at].ends_with("</pre>"));
}

#[test]
fn notes_at_of_every_row_is_after_the_table() {
    let doc = render("| A |\n|---|\n| 1 |\n| 2 |\n\ntail\n");
    for at in ["tr1", "tr2", "tr3"] {
        assert!(after(&doc, at).starts_with("<p data-at=\"p1\""), "{at}");
    }
    assert!(doc.html[..doc.blocks[0].notes_at].ends_with("</table></div>"));
}

#[test]
fn script_in_a_block_is_text() {
    let doc = render("before\n\n<script>alert(1)</script>\n\nafter\n");
    assert!(!doc.html.contains("<script"));
    assert!(doc.html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert_eq!(ats(&doc), ["p1", "p2", "p3"]);
    assert!(doc.html.contains("<p class=\"raw\" data-at=\"p2\""));
}

#[test]
fn inline_html_is_text() {
    let doc = render("a <img src=x onerror=alert(1)> b <b>bold</b>\n");
    assert!(!doc.html.contains("<img"));
    assert!(!doc.html.contains("<b>"));
    assert!(doc.html.contains("&lt;img src=x onerror=alert(1)&gt;"));
    assert_eq!(
        doc.blocks[0].text,
        "a <img src=x onerror=alert(1)> b <b>bold</b>"
    );
}

#[test]
fn raw_html_in_a_list_and_a_quote_is_text() {
    let doc = render("- <div onclick=x>a</div>\n\n> <script>b</script>\n\n<!-- hidden -->\n");
    assert!(!doc.html.contains("<div"));
    assert!(!doc.html.contains("<script"));
    assert!(!doc.html.contains("<!--"));
    assert!(doc.html.contains("&lt;!-- hidden --&gt;"));
}

#[test]
fn only_http_and_https_links_are_links() {
    let doc = render(
        "[a](javascript:alert(1)) [b](JavaScript:alert(1)) [c](data:text/html,x) [d](file:///etc/passwd) \
         [e](mailto:a@b.c) [f](/relative) [g](//host/x) [h](http://ok/x) [i](HTTPS://ok/y) [j]( javascript:x)\n",
    );
    assert!(!doc.html.contains("javascript"));
    assert!(!doc.html.contains("data:"));
    assert!(!doc.html.contains("file:"));
    assert!(!doc.html.contains("mailto"));
    assert_eq!(doc.html.matches("<a ").count(), 2);
    assert!(doc.html.contains("<a href=\"http://ok/x\">h</a>"));
    assert!(doc.html.contains("<a href=\"HTTPS://ok/y\">i</a>"));
    assert_eq!(doc.blocks[0].text, "a b c d e f g h i j");
}

#[test]
fn link_target_with_a_quote_cannot_leave_the_attribute() {
    let doc = render("[x](http://a/\"onmouseover=\"alert(1))\n<http://b/c>\n");
    assert!(!doc.html.contains("\"onmouseover"));
    assert_eq!(doc.html.matches("<a ").count(), 2);
}

#[test]
fn image_shows_only_its_alt_text() {
    let doc = render("![alt](http://x/y.png) and ![*em* alt](javascript:x \"title\")\n");
    assert!(!doc.html.contains("<img"));
    assert!(!doc.html.contains("http://x/y.png"));
    assert!(!doc.html.contains("<em>"));
    assert_eq!(doc.blocks[0].text, "alt and em alt");
    assert!(doc.html.contains(">alt and em alt</p>"));
}

#[test]
fn image_as_the_text_of_a_link_has_no_link() {
    let doc = render("[![alt](http://x/y.png)](http://x/page)\n");
    assert!(!doc.html.contains("<img"));
    assert_eq!(doc.blocks[0].text, "alt");
}

/// The tags that the renderer may write. A name with `/` is an end tag.
const KNOWN_TAGS: &str = "p /p h1 /h1 h2 /h2 h3 /h3 ul /ul ol /ol li /li section /section \
    button /button svg /svg use div /div span /span table /table thead /thead tbody /tbody \
    tr /tr th /th td /td blockquote /blockquote pre /pre code /code em /em strong /strong \
    del /del a /a br hr g /g defs /defs marker /marker path /path rect /rect circle /circle \
    ellipse /ellipse line /line polyline /polyline polygon /polygon text /text tspan /tspan";

#[test]
fn every_tag_of_the_fixture_is_known() {
    let html = render(FIXTURE).html;
    let mut rest = html.as_str();
    while let Some(start) = rest.find('<') {
        let tail = &rest[start + 1..];
        let end = tail.find(|c: char| !(c.is_ascii_alphanumeric() || c == '/'));
        let name = &tail[..end.unwrap_or(tail.len())];
        assert!(
            KNOWN_TAGS.split(' ').any(|t| t == name),
            "unknown tag {name:?}"
        );
        rest = &tail[end.unwrap_or(tail.len())..];
    }
}

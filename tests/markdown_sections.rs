//! Tests for the sections, the table wrappers and the code lines of the markdown renderer.

use nitpickrs::markdown::{Block, Document, render};

const FIXTURE: &str = include_str!("fixtures/review.md");

const MARKER: &str = "<button class=\"block-marker\" type=\"button\" tabindex=\"-1\" aria-label=\"";
const DOTS: &str = "\"><svg aria-hidden=\"true\"><use href=\"#i-dots\"/></svg></button>";

fn block<'a>(doc: &'a Document, at: &str) -> &'a Block {
    doc.blocks
        .iter()
        .find(|b| b.at == at)
        .unwrap_or_else(|| panic!("no block {at}"))
}

/// The opening tags of the sections, in order.
fn section_tags(html: &str) -> Vec<&str> {
    html.match_indices("<section")
        .map(|(i, _)| &html[i..=i + html[i..].find('>').unwrap()])
        .collect()
}

/// The sections are never nested: the depth is 0 or 1 at each tag.
fn assert_flat(html: &str) {
    let mut depth = 0_i32;
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        let tail = &rest[i..];
        if tail.starts_with("<section") {
            depth += 1;
        } else if tail.starts_with("</section>") {
            depth -= 1;
        }
        assert!((0..=1).contains(&depth), "sections are nested in {html}");
        rest = &tail[1..];
    }
    assert_eq!(depth, 0, "a section is not closed in {html}");
}

#[test]
fn two_headings_give_two_flat_sections() {
    let doc = render("# A\n\ntext\n\n## B\n\nmore\n");
    assert_eq!(
        section_tags(&doc.html),
        [
            "<section class=\"block\" data-name=\"A\">",
            "<section class=\"block\" data-name=\"B\">"
        ]
    );
    assert_flat(&doc.html);
    assert!(doc.html.starts_with(&format!(
        "<section class=\"block\" data-name=\"A\">{MARKER}Add note to A{DOTS}<h1 "
    )));
    assert!(doc.html.contains(&format!(
        "</p></section><section class=\"block\" data-name=\"B\">{MARKER}Add note to B{DOTS}<h2 "
    )));
    assert!(doc.html.ends_with("more</p></section>"));
}

#[test]
fn an_h1_followed_by_an_h2_gives_two_sections() {
    let doc = render("# A\n\n## B\n");
    assert_eq!(section_tags(&doc.html).len(), 2);
    assert_flat(&doc.html);
    assert!(doc.html.contains("</h1></section><section"));
}

#[test]
fn content_before_the_first_heading_is_a_section_without_a_name() {
    let doc = render("---\ntitle: x\n---\n\nintro\n\n---\n\n# A\n");
    assert_eq!(
        section_tags(&doc.html),
        [
            "<section class=\"block\">",
            "<section class=\"block\" data-name=\"A\">"
        ]
    );
    assert!(doc.html.starts_with(&format!(
        "<section class=\"block\">{MARKER}Add note{DOTS}<pre "
    )));
    assert_flat(&doc.html);
    assert!(doc.html.contains("<hr></section><section"));
}

#[test]
fn a_heading_in_a_list_or_a_quote_starts_no_section() {
    let doc = render("- # In a list\n\n> ## In a quote\n");
    assert_eq!(section_tags(&doc.html), ["<section class=\"block\">"]);
    assert_flat(&doc.html);
    assert!(doc.html.contains("<h1>In a list</h1>"));
    assert!(doc.html.contains("<h2>In a quote</h2>"));
    assert!(doc.blocks.iter().all(|b| b.section.is_empty()));
}

#[test]
fn a_heading_in_a_list_does_not_end_the_section() {
    let doc = render("# A\n\n- # In a list\n\ntail\n");
    assert_eq!(section_tags(&doc.html).len(), 1);
    assert_eq!(block(&doc, "h1:A/p1").section, "A");
}

#[test]
fn the_name_is_escaped() {
    let doc = render("# A \"q\" & <b> 'c'\n");
    let name = "A &quot;q&quot; &amp; &lt;b&gt; &#39;c&#39;";
    assert_eq!(
        section_tags(&doc.html),
        [format!("<section class=\"block\" data-name=\"{name}\">")]
    );
    assert!(
        doc.html
            .contains(&format!("aria-label=\"Add note to {name}\""))
    );
    assert!(!doc.html.contains("<b>"));
    assert_flat(&doc.html);
}

#[test]
fn the_name_is_the_collapsed_plain_text() {
    let doc = render("# Some  `code`   and *em*\n");
    assert_eq!(
        section_tags(&doc.html),
        ["<section class=\"block\" data-name=\"Some code and em\">"]
    );
}

#[test]
fn an_empty_heading_gives_a_section_without_a_name() {
    let doc = render("#\n\ntext\n");
    assert_eq!(section_tags(&doc.html), ["<section class=\"block\">"]);
    assert!(doc.html.contains(&format!("{MARKER}Add note{DOTS}<h1 ")));
    assert!(!doc.html.contains("data-name"));
    assert_eq!(block(&doc, "h1:").section, "");
}

#[test]
fn the_fixture_has_as_many_section_ends_as_starts() {
    let doc = render(FIXTURE);
    let starts = doc.html.matches("<section").count();
    assert_eq!(starts, doc.html.matches("</section>").count());
    // The unnamed section, and one for each of the 8 headings of the fixture.
    assert_eq!(starts, 9);
    assert_flat(&doc.html);
    assert_eq!(doc.html.matches("<button").count(), starts);
}

#[test]
fn a_block_knows_its_section() {
    let doc = render(FIXTURE);
    assert_eq!(block(&doc, "code1").section, "");
    assert_eq!(block(&doc, "p1").section, "");
    assert_eq!(block(&doc, "h1:Plan").section, "Plan");
    assert_eq!(block(&doc, "h1:Plan/p1").section, "Plan");
    assert_eq!(block(&doc, "h2:Rollout").section, "Rollout");
    assert_eq!(block(&doc, "h2:Rollout/li1").section, "Rollout");
    assert_eq!(block(&doc, "h2:Rollout/tr1").section, "Rollout");
    // The address of a repeated heading has a number, its section name does not.
    assert_eq!(block(&doc, "h2:Rollout#2").section, "Rollout");
    assert_eq!(block(&doc, "h2:Rollout#3/p1").section, "Rollout");
    assert_eq!(block(&doc, "h2:Rollout#2#2").section, "Rollout#2");
    assert_eq!(block(&doc, "h2:Rollout#2#2/p1").section, "Rollout#2");
    assert_eq!(block(&doc, "h2:Ревью плана").section, "Ревью плана");
    assert_eq!(block(&doc, "h3:Safety/p1").section, "Safety");
}

#[test]
fn a_table_is_in_a_wrapper() {
    let doc = render("# H\n\n| A |\n|---|\n| 1 |\n| 2 |\n\ntail\n");
    assert!(
        doc.html
            .contains("<div class=\"table-wrap\"><table><thead><tr data-at=\"h1:H/tr1\"")
    );
    for at in ["h1:H/tr1", "h1:H/tr2", "h1:H/tr3"] {
        let b = block(&doc, at);
        assert!(doc.html[..b.notes_at].ends_with("</table></div>"), "{at}");
        assert!(doc.html[b.notes_at..].starts_with("<p data-at=\"h1:H/p1\""));
    }
    assert_eq!(doc.html.matches("<div").count(), 1);
}

#[test]
fn a_table_in_a_quote_or_a_list_item_is_in_a_wrapper() {
    let doc = render("> | A |\n> |---|\n> | 1 |\n\n- item\n\n  | B |\n  |---|\n  | 2 |\n");
    assert_eq!(
        doc.html
            .matches("<div class=\"table-wrap\"><table>")
            .count(),
        2
    );
    assert_eq!(doc.html.matches("</table></div>").count(), 2);
    assert_flat(&doc.html);
}

#[test]
fn the_notes_of_a_table_at_the_end_come_before_the_section_end() {
    let doc = render("| A |\n|---|\n| 1 |\n");
    for b in &doc.blocks {
        assert_eq!(&doc.html[b.notes_at..], "</section>");
    }
}

/// The text of the code lines, as a list.
fn lines(html: &str) -> Vec<&str> {
    html.split("<span class=\"code-line\">")
        .skip(1)
        .map(|part| part.split("</span>").next().unwrap())
        .collect()
}

#[test]
fn each_line_of_a_code_block_is_a_span() {
    let doc = render("```\na\n\nb\n```\n");
    assert!(doc.html.contains(
        "<code><span class=\"code-line\">a\n</span><span class=\"code-line\">\n</span>\
         <span class=\"code-line\">b\n</span></code></pre>"
    ));
    assert_eq!(lines(&doc.html), ["a\n", "\n", "b\n"]);
}

#[test]
fn a_code_block_without_a_last_line_break_closes_its_line() {
    // An unclosed fence at the end of the file.
    let doc = render("```\na\nb");
    let n = doc.html.matches("<span class=\"code-line\">").count();
    assert_eq!(n, doc.html.matches("</span>").count());
    assert!(doc.html.contains("</span></code></pre>"));
    assert_eq!(block(&doc, "code1").text, "a b");
}

#[test]
fn the_text_of_a_code_block_is_unchanged() {
    let doc = render("```rust\nfn main() {\n    let x = \"a & b\";\n}\n```\n");
    assert_eq!(
        block(&doc, "code1").text,
        "fn main() { let x = \"a & b\"; }"
    );
    assert_eq!(
        lines(&doc.html),
        [
            "fn main() {\n",
            "    let x = &quot;a &amp; b&quot;;\n",
            "}\n"
        ]
    );
    assert!(
        doc.html
            .contains("data-q=\"fn main() { let x = &quot;a &amp; b&quot;; }\"")
    );
}

#[test]
fn a_code_block_without_text_has_no_line() {
    let doc = render("```\n```\n");
    assert!(
        doc.html
            .contains("<pre data-at=\"code1\" tabindex=\"0\"><code></code></pre>")
    );
    assert_eq!(lines(&doc.html), Vec::<&str>::new());
}

#[test]
fn code_in_a_list_item_has_lines() {
    let doc = render("- item\n\n  ```\n  one\n  two\n  ```\n");
    assert!(doc.html.contains(
        "<code><span class=\"code-line\">one\n</span><span class=\"code-line\">two\n</span></code>"
    ));
    assert_eq!(block(&doc, "code1").text, "one two");
}

#[test]
fn code_in_a_quote_has_lines() {
    let doc = render("> ```\n> one\n>\n> two\n> ```\n");
    assert!(doc.html.contains(
        "<pre><code><span class=\"code-line\">one\n</span><span class=\"code-line\">\n</span>\
         <span class=\"code-line\">two\n</span></code></pre>"
    ));
    assert_eq!(block(&doc, "quote1").text, "one two");
}

#[test]
fn the_metadata_block_has_lines() {
    let doc = render("---\ntitle: Plan\nowner: team\n---\n");
    assert_eq!(lines(&doc.html), ["title: Plan\n", "owner: team\n"]);
    assert_eq!(block(&doc, "code1").text, "title: Plan owner: team");
}

#[test]
fn the_text_of_every_block_of_the_fixture_has_no_markup() {
    let doc = render(FIXTURE);
    for b in &doc.blocks {
        assert!(!b.text.contains("code-line"), "{}", b.at);
        assert!(!b.text.contains("<span"), "{}", b.at);
    }
}

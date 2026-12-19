//! Tests for earlier notes on the nodes and edges of a diagram, after the diagram changed.

use nitpickrs::answer::Note;
use nitpickrs::earlier::{Placed, place};
use nitpickrs::markdown::{Document, render};

const BLOCK: &str = "h2:Design/diagram1";

/// A plan with one flowchart under `## Design`.
fn plan(lines: &[&str]) -> Document {
    render(&format!(
        "# Plan\n\n## Design\n\n```mermaid\nflowchart LR\n{}\n```\n\nThe cache sits in front of the database.\n",
        lines
            .iter()
            .map(|l| format!("    {l}"))
            .collect::<Vec<_>>()
            .join("\n")
    ))
}

const BEFORE: [&str; 2] = [
    "API[API server] --> Cache[(Cache)]",
    "Cache --> DB[Database]",
];

fn note(key: &str, quote: &str) -> Note {
    Note {
        at: format!("{BLOCK}/{key}"),
        quote: Some(quote.to_owned()),
        note: "remark".to_owned(),
    }
}

/// Places one note and gives the address of its block and the `changed` flag.
fn placed(doc: &Document, n: Note) -> (Option<String>, bool) {
    let p: Placed = place(doc, vec![n]).remove(0);
    (p.block.map(|i| doc.blocks[i].at.clone()), p.changed)
}

/// The result of `placed` for a note found at the part `key` of the diagram.
fn found(key: &str, changed: bool) -> (Option<String>, bool) {
    (Some(format!("{BLOCK}/{key}")), changed)
}

/// Each note keeps its address and its quote in the earlier run.
#[test]
fn the_quotes_of_the_earlier_run_are_the_block_texts() {
    let doc = plan(&BEFORE);
    let text = |key: &str| {
        let at = format!("{BLOCK}/{key}");
        doc.blocks
            .iter()
            .find(|b| b.at == at)
            .map_or_else(|| panic!("no block {at}"), |b| b.text.clone())
    };
    assert_eq!(text("node:Cache"), "Cache");
    assert_eq!(text("edge:API->Cache"), "API server -> Cache");
    for key in ["node:Cache", "edge:API->Cache"] {
        assert_eq!(placed(&doc, note(key, &text(key))), found(key, false));
    }
}

#[test]
fn a_node_note_is_found_after_a_node_is_added_above_it() {
    let doc = plan(&["Auth[Login] --> API", BEFORE[0], BEFORE[1]]);
    assert_eq!(
        placed(&doc, note("node:Cache", "Cache")),
        found("node:Cache", false)
    );
}

#[test]
fn a_label_change_keeps_the_address_and_marks_the_text_changed() {
    let doc = plan(&[
        "API[API server] --> Cache[(Store)]",
        "Cache --> DB[Database]",
    ]);
    let n = note("node:Cache", "Cache");
    assert_eq!(placed(&doc, n.clone()), found("node:Cache", true));
    let html = nitpickrs::review::render("plan.md", &doc, &place(&doc, vec![n]), 600, 600, None);
    assert!(html.contains("<span class=\"tag\">text changed</span>"));
}

#[test]
fn an_id_change_with_the_same_label_is_found_by_the_quote() {
    let doc = plan(&[
        "API[API server] --> Store[(Cache)]",
        "Store --> DB[Database]",
    ]);
    // The edges of the node contain its label too. Only the node has it as its whole text.
    assert_eq!(
        placed(&doc, note("node:Cache", "Cache")),
        found("node:Store", false)
    );
}

#[test]
fn an_edge_note_is_found_after_an_edge_is_added_above_it() {
    let doc = plan(&["Auth[Login] --> API", BEFORE[0], BEFORE[1]]);
    assert_eq!(
        placed(&doc, note("edge:API->Cache", "API server -> Cache")),
        found("edge:API->Cache", false)
    );
}

#[test]
fn a_note_whose_node_is_gone_has_no_block() {
    let doc = plan(&["API[API server] --> Cache[(Cache)]"]);
    let earlier = place(&doc, vec![note("node:DB", "Database")]);
    assert_eq!(earlier[0].block, None);
    let html = nitpickrs::review::render("plan.md", &doc, &earlier, 600, 600, None);
    let orphans = html
        .find("<section id=\"orphans\">")
        .expect("the list of notes without a block");
    assert!(html[orphans..].contains(&format!("{BLOCK}/node:DB")));
}

#[test]
fn the_notes_of_nodes_and_edges_go_after_the_diagram() {
    let doc = plan(&BEFORE);
    let diagram = doc
        .blocks
        .iter()
        .find(|b| b.at == BLOCK)
        .expect("the diagram block");
    assert!(doc.html[..diagram.notes_at].ends_with("</svg></div>"));
    let parts: Vec<_> = doc
        .blocks
        .iter()
        .filter(|b| b.at.starts_with(&format!("{BLOCK}/")))
        .collect();
    assert_eq!(parts.len(), 5);
    for b in parts {
        assert_eq!(b.notes_at, diagram.notes_at, "{}", b.at);
        assert_eq!(b.section, "Design", "{}", b.at);
    }
    let earlier = place(
        &doc,
        vec![
            note("edge:API->Cache", "API server -> Cache"),
            note("node:DB", "Database"),
        ],
    );
    let html = nitpickrs::review::render("plan.md", &doc, &earlier, 600, 600, None);
    let svg_end = html.find("</svg></div>").expect("the diagram");
    let first = html
        .find("<aside class=\"earlier\">")
        .expect("an earlier note");
    assert_eq!(first, svg_end + "</svg></div>".len());
    assert_eq!(html.matches("<aside class=\"earlier\">").count(), 2);
}

/// A note on the whole diagram quotes the start of its source, as on a code block.
/// The page takes the quote from `data-q`. After a rename of the heading the address is gone,
/// and the note finds the diagram block by its quote.
#[test]
fn a_whole_diagram_note_finds_its_block_after_a_heading_rename() {
    let before = plan(&BEFORE);
    let mark = format!("data-at=\"{BLOCK}\" data-q=\"");
    let Some(i) = before.html.find(&mark) else {
        panic!("no data-q on the diagram block in {}", before.html);
    };
    let quote = &before.html[i + mark.len()..];
    let quote = &quote[..quote.find('"').unwrap_or(0)];
    assert_eq!(
        quote,
        "flowchart LR API[API server] --&gt; Cache[(Cache)] Cache --&gt; DB[Database]"
    );

    let renamed = render(&before_source().replace("## Design", "## Architecture"));
    let n = Note {
        at: BLOCK.to_owned(),
        quote: Some(quote.replace("&gt;", ">")),
        note: "remark".to_owned(),
    };
    let p = place(&renamed, vec![n]).remove(0);
    let at = p.block.map(|i| renamed.blocks[i].at.clone());
    assert_eq!(
        (at.as_deref(), p.changed),
        (Some("h2:Architecture/diagram1"), false)
    );
}

/// The source of [`plan`] with [`BEFORE`].
fn before_source() -> String {
    format!(
        "# Plan\n\n## Design\n\n```mermaid\nflowchart LR\n{}\n```\n\nThe cache sits in front of the database.\n",
        BEFORE
            .iter()
            .map(|l| format!("    {l}"))
            .collect::<Vec<_>>()
            .join("\n")
    )
}

#[test]
fn a_whole_diagram_note_works_for_timeline_and_gantt() {
    for md in [
        include_str!("fixtures/diagram_timeline.md"),
        include_str!("fixtures/diagram_gantt.md"),
    ] {
        let doc = render(md);
        let n = Note {
            at: "diagram1".into(),
            quote: Some(doc.blocks[0].text.clone()),
            note: "Check dates".into(),
        };
        assert_eq!(placed(&doc, n), (Some("diagram1".into()), false));
    }
}
#[test]
fn a_moved_gantt_task_is_found_by_the_quote() {
    let doc = render(
        "## Design\nReview the plan.\n\n```mermaid\ngantt\nPlan :2026-12-01, 1d\nReview :2026-12-02, 1d\n```",
    );
    assert_eq!(
        placed(&doc, note("node:gantt_0", "Review")),
        found("node:gantt_1", false)
    );
}

#[test]
fn slash_in_a_period_does_not_turn_a_node_note_into_a_diagram_note() {
    let doc = render("## Design\n```mermaid\ntimeline\ntitle 12/19 Launch\nNext : Test\n```");
    assert_eq!(
        placed(&doc, note("node:1:12/19", "12/19 Launch")),
        (None, false)
    );
}

#[test]
fn an_explicit_gantt_like_id_keeps_its_note_on_a_renamed_node() {
    for doc in [
        plan(&["gantt_0[Review plan] --> B[Review]"]),
        render(
            "## Design\n```mermaid\ngantt\nReview plan :gantt_0, 2026-01-01, 1d\nReview :b, 2026-01-02, 2d\n```",
        ),
    ] {
        assert_eq!(
            placed(&doc, note("node:gantt_0", "Review")),
            found("node:gantt_0", false)
        );
    }
}

#[test]
fn an_automatic_task_matches_the_displayed_quote_of_a_long_label() {
    let quote = "A".repeat(80);
    let doc = render(&format!(
        "## Design\n{quote}.\n\n```mermaid\ngantt\nPlan :2026-01-01, 1d\n{quote} suffix :2026-01-02, 2d\n```"
    ));
    assert_eq!(
        placed(&doc, note("node:gantt_0", &quote)),
        found("node:gantt_1", false)
    );
}

#[test]
fn a_duplicate_task_id_falls_back_to_code() {
    let doc =
        render("```mermaid\ngantt\nPlan :gantt_1, 2026-01-01, 1d\nReview :2026-01-02, 2d\n```");
    assert_eq!(doc.blocks.len(), 1);
}

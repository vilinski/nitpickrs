//! Notes on a diagram and its parts in a plan with discussions.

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

#[test]
fn the_quotes_of_nodes_and_edges_are_the_block_texts() {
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
    assert!(doc.html.contains(
        "data-q=\"flowchart LR API[API server] --&gt; Cache[(Cache)] Cache --&gt; DB[Database]\""
    ));
}

#[test]
fn preview_has_no_note_targets_and_distinct_svg_ids() {
    let plan =
        nitpickrs::markdown::discussion::review(include_str!("fixtures/live-diagram-notes.md"))
            .unwrap();
    let page = nitpickrs::review::render("Plan", &plan, 60, 30, None);
    let (review, preview) = page.split_once("<div id=\"clean\">").unwrap();
    assert!(review.contains("data-at=\"h2:Flow/diagram1/node:Draft\""));
    assert!(review.contains("</svg></div><details data-at=\"h2:Flow/d1\""));
    let preview = preview.split_once("<div id=\"card\"").unwrap().0;
    assert!(preview.contains("<svg"));
    assert!(!preview.contains("data-at="));
    assert!(!preview.contains("<details"));
    for id in preview
        .split(" id=\"")
        .skip(1)
        .filter_map(|s| s.split_once('"').map(|x| x.0))
    {
        assert!(
            !review.contains(&format!(" id=\"{id}\"")),
            "duplicate id {id}"
        );
    }
}

#[test]
fn a_duplicate_task_id_falls_back_to_code() {
    let doc =
        render("```mermaid\ngantt\nPlan :gantt_1, 2026-01-01, 1d\nReview :2026-01-02, 2d\n```");
    assert_eq!(doc.blocks.len(), 1);
}

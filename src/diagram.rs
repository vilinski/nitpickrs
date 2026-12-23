//! The render of a Mermaid block to a cleaned inline SVG.
//!
//! nitpickrs renders flowchart, sequence, state, timeline and Gantt diagrams.
//! Each node and edge gets an address below the address of the diagram block (see [`address`]).
//! The cleaner keeps only safe SVG and writes the addresses into it (see [`clean`]).
//! The look comes from the design, not from the source (see [`theme`]).
//! The render writes no file.

pub mod address;
pub mod clean;
pub mod colors;
pub mod repair;
mod schedule;
pub mod shape;
pub mod theme;

use std::collections::{BTreeMap, HashMap};
use std::panic::{AssertUnwindSafe, catch_unwind};

use mermaid_rs_renderer::layout::DiagramData;
use mermaid_rs_renderer::{
    DiagramKind, Graph, Layout, NodeLayout, compute_layout, parse_mermaid, render_svg,
};

use crate::markdown::{QUOTE_CHARS, collapse};
use clean::{Mark, Marks};
use colors::{Author, Paint};
use shape::NodeBox;

/// A node or an edge of a rendered diagram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The address, for example `h2:Design/diagram1/edge:API->Cache`.
    pub at: String,
    /// The label. An edge without a label has `<from label> -> <to label>`.
    pub text: String,
}

/// A rendered diagram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    /// The cleaned SVG.
    pub svg: String,
    /// The nodes in source order, then the edges in source order.
    pub items: Vec<Item>,
}

/// Why a diagram does not render. The block then shows as a code block.
#[derive(Debug, thiserror::Error)]
pub enum DiagramError {
    /// The source has a syntax error.
    #[error("the diagram has a syntax error: {0}")]
    Parse(String),
    /// nitpickrs does not render this diagram type.
    #[error("nitpickrs does not render the diagram type {0}")]
    Kind(String),
    /// The renderer stopped with a panic.
    #[error("the diagram renderer stopped with a panic")]
    Panic,
    /// The SVG of the renderer is not well-formed.
    #[error("the SVG of the diagram renderer is not well-formed: {0}")]
    Svg(#[from] quick_xml::Error),
}

/// Renders a Mermaid block.
///
/// `block` is the address of the diagram block, and `number` counts the diagrams of the
/// document from 1. The ids of the SVG get the prefix `d<number>-`.
///
/// # Errors
///
/// Returns a [`DiagramError`] for a syntax error, a diagram type that nitpickrs does not
/// render, a panic of the renderer, or an SVG that is not well-formed.
pub fn render(source: &str, block: &str, number: usize) -> Result<Rendered, DiagramError> {
    catch_unwind(AssertUnwindSafe(|| draw(source, Some(block), number)))
        .map_err(|_| DiagramError::Panic)?
}

/// Renders a Mermaid block of a page without notes: the SVG has no address and no `tabindex`.
///
/// # Errors
///
/// Returns a [`DiagramError`] as [`render`] does.
pub fn render_plain(source: &str, number: usize) -> Result<Rendered, DiagramError> {
    catch_unwind(AssertUnwindSafe(|| draw(source, None, number)))
        .map_err(|_| DiagramError::Panic)?
}

/// Parses, lays out and draws the source with the fixed theme.
///
/// The renderer gets no style of the source. Only the checked author colors of the nodes
/// stay, and the cleaner writes them into the SVG (see [`colors`]).
/// Without a `block` the SVG has no addresses.
fn draw(source: &str, block: Option<&str>, number: usize) -> Result<Rendered, DiagramError> {
    let with_notes = block.is_some();
    let block = block.unwrap_or_default();
    let parsed = parse_mermaid(source).map_err(|e| DiagramError::Parse(e.to_string()))?;
    let mut graph = parsed.graph;
    if !matches!(
        graph.kind,
        DiagramKind::Flowchart
            | DiagramKind::Sequence
            | DiagramKind::State
            | DiagramKind::Timeline
            | DiagramKind::Gantt
    ) {
        return Err(DiagramError::Kind(format!("{:?}", graph.kind)));
    }
    let authors = if matches!(
        graph.kind,
        DiagramKind::Sequence | DiagramKind::Timeline | DiagramKind::Gantt
    ) {
        HashMap::new()
    } else {
        colors::authors(source, &graph.node_classes)
    };
    // Links and styles of the source do not reach the renderer. `parsed.init_config` is not
    // used.
    graph.node_links.clear();
    graph.class_defs.clear();
    graph.node_classes.clear();
    graph.node_styles.clear();
    graph.subgraph_styles.clear();
    graph.subgraph_classes.clear();
    graph.edge_styles.clear();
    graph.edge_style_default = None;
    if graph.kind == DiagramKind::Flowchart {
        for edge in &mut graph.edges {
            if let Some(label) = &mut edge.label {
                *label = unquote(label).to_owned();
            }
        }
    }
    if matches!(graph.kind, DiagramKind::Timeline | DiagramKind::Gantt) {
        return schedule::render(graph, block, with_notes, number);
    }
    let theme = theme::theme(graph.kind);
    let config = theme::layout();
    let mut layout = compute_layout(&graph, &theme, &config);
    repair::repair(graph.direction, &mut layout);
    let svg = theme::frame(render_svg(&layout, &theme, &config), &layout, &config);
    let labels = labels(&graph, &layout);
    let (mut items, nodes) = nodes(&graph, &layout, &labels, &authors, block);
    let edges = edges(&layout, &labels, block);
    let marks: Vec<Mark> = edges.iter().map(mark).collect();
    let svg = clean::clean(
        &svg,
        &Marks {
            number,
            notes: with_notes,
            edges: &marks,
            nodes: &nodes,
        },
    )?;
    items.extend(edges);
    Ok(Rendered { svg, items })
}

/// The label of each node id: the lines of the layout, or the label of the source.
fn labels(graph: &Graph, layout: &Layout) -> BTreeMap<String, String> {
    graph
        .nodes
        .iter()
        .map(|(id, node)| {
            let label = layout
                .nodes
                .get(id)
                .map(|n| n.label.lines.join(" "))
                .filter(|l| !l.trim().is_empty())
                .unwrap_or_else(|| node.label.clone());
            (id.clone(), label)
        })
        .collect()
}

/// The nodes in source order, and the box of each node that the renderer draws, in draw order.
fn nodes(
    graph: &Graph,
    layout: &Layout,
    labels: &BTreeMap<String, String>,
    authors: &HashMap<String, Author>,
    block: &str,
) -> (Vec<Item>, Vec<NodeBox>) {
    let order: Vec<&String> = if graph.kind == DiagramKind::Sequence {
        graph.sequence_participants.iter().collect()
    } else {
        let mut ids: Vec<&String> = graph.nodes.keys().collect();
        ids.sort_by_key(|id| graph.node_order.get(*id).copied().unwrap_or(usize::MAX));
        ids
    };
    let items: Vec<Item> = order
        .into_iter()
        .filter(|id| layout.nodes.get(*id).is_some_and(|n| !n.hidden))
        .filter_map(|id| {
            Some(Item {
                at: address::node(block, id)?,
                text: labels.get(id).cloned().unwrap_or_else(|| id.clone()),
            })
        })
        .collect();
    let mark_of = |id: &str| {
        let at = address::node(block, id)?;
        items.iter().find(|i| i.at == at).map(mark)
    };
    // The renderer draws the nodes in the order of `layout.nodes`, then the footboxes of a
    // sequence diagram.
    let footboxes: &[NodeLayout] = match &layout.diagram {
        DiagramData::Sequence(s) => &s.footboxes,
        _ => &[],
    };
    let paint = |n: &NodeLayout| {
        let index = graph
            .sequence_participants
            .iter()
            .position(|p| *p == n.id)
            .unwrap_or(0);
        Paint {
            scheme: colors::scheme(graph.kind, n.shape, index),
            author: authors.get(&n.id).cloned().unwrap_or_default(),
        }
    };
    let boxes = layout
        .nodes
        .values()
        .filter(|n| !n.hidden && n.anchor_subgraph.is_none())
        .chain(footboxes)
        .map(|n| NodeBox {
            mark: mark_of(&n.id),
            x: n.x,
            y: n.y,
            width: n.width,
            height: n.height,
            paint: paint(n),
        })
        .collect();
    (items, boxes)
}

/// The label without one pair of surrounding `"`.
///
/// mermaid-rs-renderer keeps the quote marks of a label such as `A -->|"text"| B`.
fn unquote(label: &str) -> &str {
    let trimmed = label.trim();
    trimmed
        .strip_prefix('"')
        .and_then(|l| l.strip_suffix('"'))
        .unwrap_or(label)
}

/// The edges in source order. The edge at index N is `edge-N` in the SVG.
fn edges(layout: &Layout, labels: &BTreeMap<String, String>, block: &str) -> Vec<Item> {
    let mut count = address::Edges::default();
    let name = |id: &str| {
        let short = address::name(id);
        if short == address::STATE_END {
            short.to_owned()
        } else {
            labels.get(id).cloned().unwrap_or_else(|| id.to_owned())
        }
    };
    layout
        .edges
        .iter()
        .map(|e| {
            let label = e
                .label
                .as_ref()
                .map(|l| l.lines.join(" "))
                .filter(|l| !l.trim().is_empty());
            Item {
                at: count.next(block, &e.from, &e.to),
                text: label.unwrap_or_else(|| format!("{} -> {}", name(&e.from), name(&e.to))),
            }
        })
        .collect()
}

/// The address and the quote of an item, as the page reads them.
fn mark(item: &Item) -> Mark {
    let text = collapse(&item.text);
    let q: String = text.chars().take(QUOTE_CHARS).collect();
    Mark {
        at: item.at.clone(),
        q: q.trim_end().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quoted_edge_label_loses_its_quote_marks() {
        let rendered = render("flowchart LR\n  A -->|\"text\"| B\n", "d", 1).unwrap();
        let edge = rendered
            .items
            .iter()
            .find(|i| i.at == "d/edge:A->B")
            .unwrap();
        assert_eq!(edge.text, "text");
        assert_eq!(mark(edge).q, "text");
        assert!(rendered.svg.contains(">text</tspan>"), "{}", rendered.svg);
        assert!(!rendered.svg.contains("&quot;"), "{}", rendered.svg);
    }

    #[test]
    fn unquote_strips_one_pair_only() {
        assert_eq!(unquote("\"a\""), "a");
        assert_eq!(unquote("\"\"a\"\""), "\"a\"");
        assert_eq!(unquote("\"a"), "\"a");
        assert_eq!(unquote("a \"b\""), "a \"b\"");
        assert_eq!(unquote("\""), "\"");
    }

    /// The number of `<g class="node">` groups with the address, and the elements in them.
    fn groups(svg: &str, at: &str) -> Vec<String> {
        let open = format!("<g class=\"node\" data-at=\"{at}\"");
        svg.match_indices(&open)
            .map(|(i, _)| {
                let rest = &svg[i..];
                let end = rest.find("</text></g>").map_or(rest.len(), |e| e + 11);
                rest[..end].to_owned()
            })
            .collect()
    }

    /// A node id, the name of its shape element and the count of its groups.
    type Expected<'a> = &'a [(&'a str, &'a str, usize)];

    #[test]
    fn each_node_shape_and_label_is_in_a_node_group() {
        let cases: [(&str, Expected); 3] = [
            (
                "flowchart LR\n  A{Decide} --> B((Round))\n  B --> C[Box]\n",
                &[("A", "<polygon", 1), ("B", "<circle", 1), ("C", "<rect", 1)],
            ),
            (
                "stateDiagram-v2\n  [*] --> Idle\n  Idle --> Busy : go\n  Busy --> [*]\n",
                &[("Idle", "<rect", 1), ("Busy", "<rect", 1)],
            ),
            (
                "sequenceDiagram\n  participant A as Alice\n  A->>B: hi\n",
                // A participant has a box at the top and at the bottom.
                &[("A", "<rect", 2), ("B", "<rect", 2)],
            ),
        ];
        for (source, nodes) in cases {
            let svg = render(source, "d", 1).unwrap().svg;
            assert!(!svg.contains("node-hit"), "{svg}");
            for (id, shape, count) in nodes {
                let groups = groups(&svg, &format!("d/node:{id}"));
                assert_eq!(groups.len(), *count, "{id} in {svg}");
                for g in groups {
                    let inner = &g[g.find('>').unwrap_or(0) + 1..];
                    assert!(inner.starts_with(shape), "{id}: {g}");
                    assert!(g.contains("<text "), "{id}: {g}");
                }
            }
        }
    }
}

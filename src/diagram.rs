//! The render of a Mermaid block to a cleaned inline SVG.
//!
//! nitpickrs renders 3 diagram types: flowchart, sequence and state.
//! Each node and edge gets an address below the address of the diagram block (see [`address`]).
//! The cleaner keeps only safe SVG and writes the addresses into it (see [`clean`]).
//! The look comes from the design, not from the source (see [`theme`]).
//! The render writes no file.

pub mod address;
pub mod clean;
pub mod theme;

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use mermaid_rs_renderer::layout::DiagramData;
use mermaid_rs_renderer::{
    DiagramKind, Graph, Layout, NodeLayout, compute_layout, parse_mermaid, render_svg,
};

use crate::markdown::{QUOTE_CHARS, collapse};
use clean::{Hit, Mark, Marks};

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
    let (graph, layout, svg) =
        catch_unwind(AssertUnwindSafe(|| draw(source))).map_err(|_| DiagramError::Panic)??;
    let labels = labels(&graph, &layout);
    let (mut items, nodes) = nodes(&graph, &layout, &labels, block);
    let edges = edges(&layout, &labels, block);
    let marks: Vec<Mark> = edges.iter().map(mark).collect();
    let svg = clean::clean(
        &svg,
        &Marks {
            number,
            edges: &marks,
            nodes: &nodes,
        },
    )?;
    items.extend(edges);
    Ok(Rendered { svg, items })
}

/// Parses, lays out and draws the source with the fixed theme.
fn draw(source: &str) -> Result<(Graph, Layout, String), DiagramError> {
    let parsed = parse_mermaid(source).map_err(|e| DiagramError::Parse(e.to_string()))?;
    let mut graph = parsed.graph;
    if !matches!(
        graph.kind,
        DiagramKind::Flowchart | DiagramKind::Sequence | DiagramKind::State
    ) {
        return Err(DiagramError::Kind(format!("{:?}", graph.kind)));
    }
    // Links and styles of the source do not reach the SVG. `parsed.init_config` is not used.
    graph.node_links.clear();
    graph.class_defs.clear();
    graph.node_classes.clear();
    graph.node_styles.clear();
    graph.subgraph_styles.clear();
    graph.subgraph_classes.clear();
    graph.edge_styles.clear();
    graph.edge_style_default = None;
    let theme = theme::theme();
    let config = theme::layout();
    let layout = compute_layout(&graph, &theme, &config);
    let svg = render_svg(&layout, &theme, &config);
    Ok((graph, layout, svg))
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

/// The nodes in source order, and the boxes on which they can be picked.
fn nodes(
    graph: &Graph,
    layout: &Layout,
    labels: &BTreeMap<String, String>,
    block: &str,
) -> (Vec<Item>, Vec<Hit>) {
    let order: Vec<&String> = if graph.kind == DiagramKind::Sequence {
        graph.sequence_participants.iter().collect()
    } else {
        let mut ids: Vec<&String> = graph.nodes.keys().collect();
        ids.sort_by_key(|id| graph.node_order.get(*id).copied().unwrap_or(usize::MAX));
        ids
    };
    let footboxes: &[NodeLayout] = match &layout.diagram {
        DiagramData::Sequence(s) => &s.footboxes,
        _ => &[],
    };
    let mut items = Vec::new();
    let mut hits = Vec::new();
    for id in order {
        let (Some(at), Some(node)) = (address::node(block, id), layout.nodes.get(id)) else {
            continue;
        };
        if node.hidden {
            continue;
        }
        let item = Item {
            at,
            text: labels.get(id).cloned().unwrap_or_else(|| id.clone()),
        };
        let boxes = std::iter::once(node).chain(footboxes.iter().filter(|f| &f.id == id));
        for b in boxes {
            hits.push(Hit {
                mark: mark(&item),
                x: b.x,
                y: b.y,
                width: b.width,
                height: b.height,
            });
        }
        items.push(item);
    }
    (items, hits)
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

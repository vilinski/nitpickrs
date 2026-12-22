//! The cleaner of the SVG of the renderer.
//!
//! quick-xml reads the SVG, and the cleaner writes it again with only the elements and the
//! attributes of an allow-list.
//! Each other element is removed with its content.
//! Each id gets the prefix of the diagram, and a `url(#id)` stays only when the id is in the
//! same SVG.
//! The cleaner also gives each node and edge its `data-at` and `data-q`.
//! An edge is a `<g class="edge">` around its path, and its label gets the mark itself.
//! A node is a `<g class="node">` around its shape and its label text (see [`super::shape`]).
//! Each color of the theme in a `fill` or a `stroke` becomes its `var(--dg-...)` name (see
//! [`super::theme::var`]), so the diagram follows the color theme of the page.

use std::collections::HashSet;
use std::fmt::Write as _;

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use super::shape::{self, NodeBox, Top};
use super::theme::{self, EDGE_LABEL_FILL, EDGE_LABEL_TEXT, FONT};
use crate::page::escape;

/// The elements that stay. Each other element is removed with its content.
pub const ELEMENTS: [&str; 13] = [
    "svg", "g", "defs", "marker", "path", "rect", "circle", "ellipse", "line", "polyline",
    "polygon", "text", "tspan",
];

/// The geometry attributes that stay.
const GEOMETRY: [&str; 25] = [
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "dx",
    "dy",
    "width",
    "height",
    "d",
    "points",
    "refX",
    "refY",
    "markerWidth",
    "markerHeight",
    "markerUnits",
    "orient",
    "pathLength",
    "rotate",
];

/// The other attributes that stay with their value.
const OTHER: [&str; 6] = [
    "transform",
    "text-anchor",
    "dominant-baseline",
    "marker-start",
    "marker-end",
    "viewBox",
];

/// Tells if an attribute name is on the allow-list.
///
/// `id`, `data-at` and `data-q` are on the list too, but only the cleaner writes them.
#[must_use]
pub fn allowed_attribute(name: &str) -> bool {
    GEOMETRY.contains(&name)
        || OTHER.contains(&name)
        || matches!(name, "class" | "id" | "data-at" | "data-q")
        || name.starts_with("fill")
        || name.starts_with("stroke")
        || name.starts_with("font-")
}

/// The address and the quote of a node or an edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// The address, for example `h2:Design/diagram1/node:Cache`.
    pub at: String,
    /// The quote: the first characters of the text of the item.
    pub q: String,
}

/// What the cleaner adds to the SVG.
#[derive(Debug)]
pub struct Marks<'a> {
    /// The number of the diagram in the document. The ids get the prefix `d<number>-`.
    pub number: usize,
    /// The page has notes, so the marks go into the SVG. Without it the SVG has no address.
    pub notes: bool,
    /// The mark of each edge. The edge `edge-N` of the renderer gets the mark at index N.
    pub edges: &'a [Mark],
    /// The box of each node that the renderer draws, in draw order.
    pub nodes: &'a [NodeBox],
}

/// One open element of the output.
struct Open {
    name: String,
    /// The element is an edge path in a group, so the group closes after it.
    group: bool,
    /// The element is in the label of an edge.
    label: bool,
    /// The index of the element in the top-level elements, when it is one.
    top: Option<usize>,
}

/// Cleans the SVG of the renderer.
///
/// # Errors
///
/// Returns the error of quick-xml when the SVG is not well-formed.
pub fn clean(svg: &str, marks: &Marks<'_>) -> Result<String, quick_xml::Error> {
    with_groups(svg, marks, &[])
}

/// Attach a mark to each schedule group by its source index.
pub(super) fn with_groups(
    svg: &str,
    marks: &Marks<'_>,
    groups: &[Mark],
) -> Result<String, quick_xml::Error> {
    let ids = ids(svg)?;
    let mut out = Cleaner {
        out: String::with_capacity(svg.len()),
        prefix: format!("d{}-", marks.number),
        ids,
        marks,
        groups,
        open: Vec::new(),
        skip: 0,
        tops: Vec::new(),
    };
    let mut reader = Reader::from_str(svg);
    loop {
        match reader.read_event()? {
            Event::Eof => break,
            event => out.event(event)?,
        }
    }
    Ok(out.out)
}

/// The ids of all elements of the SVG.
fn ids(svg: &str) -> Result<HashSet<String>, quick_xml::Error> {
    let mut ids = HashSet::new();
    let mut reader = Reader::from_str(svg);
    loop {
        match reader.read_event()? {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) => {
                for attr in e.attributes() {
                    let attr = attr?;
                    if attr.key.as_ref() == b"id" {
                        ids.insert(attr.normalized_value(XmlVersion::Implicit1_0)?.into_owned());
                    }
                }
            }
            _ => {}
        }
    }
    Ok(ids)
}

struct Cleaner<'a> {
    out: String,
    prefix: String,
    ids: HashSet<String>,
    marks: &'a Marks<'a>,
    groups: &'a [Mark],
    open: Vec<Open>,
    /// The depth inside an element that is removed with its content.
    skip: usize,
    /// The elements directly in the root `svg`.
    tops: Vec<Top>,
}

impl Cleaner<'_> {
    fn event(&mut self, event: Event<'_>) -> Result<(), quick_xml::Error> {
        if self.skip > 0 {
            match event {
                Event::Start(_) => self.skip += 1,
                Event::End(_) => self.skip -= 1,
                _ => {}
            }
            return Ok(());
        }
        match event {
            Event::Start(e) => self.element(&e, false)?,
            Event::Empty(e) => self.element(&e, true)?,
            Event::End(_) => self.end(),
            Event::Text(t) if self.in_text() => self.out.push_str(&escape(&t.decode()?)),
            Event::CData(t) if self.in_text() => self.out.push_str(&escape(&t.decode()?)),
            Event::GeneralRef(r) if self.in_text() => self.reference(&r)?,
            _ => {}
        }
        Ok(())
    }

    /// Text stays only inside `text` and `tspan`.
    fn in_text(&self) -> bool {
        self.open
            .last()
            .is_some_and(|o| o.name == "text" || o.name == "tspan")
    }

    /// Writes a character or a predefined entity in text. Other entities are removed.
    fn reference(&mut self, r: &BytesRef<'_>) -> Result<(), quick_xml::Error> {
        if r.is_char_ref() {
            if let Some(c) = r.resolve_char_ref()? {
                self.out.push_str(&escape(c.encode_utf8(&mut [0; 4])));
            }
        } else if let Some(s) = resolve_predefined_entity(&r.decode()?) {
            self.out.push_str(&escape(s));
        }
        Ok(())
    }

    fn element(&mut self, e: &BytesStart<'_>, empty: bool) -> Result<(), quick_xml::Error> {
        let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
        if !ELEMENTS.contains(&name.as_str()) {
            if !empty {
                self.skip = 1;
            }
            return Ok(());
        }
        let mut attrs = Vec::new();
        for attr in e.attributes() {
            let attr = attr?;
            let key = String::from_utf8_lossy(attr.key.as_ref()).into_owned();
            let value = attr.normalized_value(XmlVersion::Implicit1_0)?.into_owned();
            attrs.push((key, value));
        }
        let value = |key: &str| {
            attrs
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
        };
        let edge_mark = |id: Option<&str>| {
            id.and_then(|id| id.strip_prefix("edge-"))
                .and_then(|n| n.parse::<usize>().ok())
                .and_then(|n| self.marks.edges.get(n))
        };
        // The path of an edge is in a group with the mark. Each other element of the edge
        // is a part of its label and gets the mark itself.
        let path_of = (name == "path").then(|| edge_mark(value("id"))).flatten();
        let label_of = edge_mark(value("data-edge-id")).filter(|_| path_of.is_none());
        let label = label_of.is_some() || self.open.last().is_some_and(|o| o.label);
        let top = (self.open.len() == 1).then(|| {
            self.tops.push(Top {
                start: self.out.len(),
                end: self.out.len(),
                bounds: shape::bounds(&name, &attrs),
            });
            self.tops.len() - 1
        });

        if let Some(mark) = path_of {
            self.out.push_str("<g class=\"edge\"");
            push_mark(&mut self.out, mark, self.marks.notes);
            self.out.push('>');
            if let Some(d) = value("d") {
                let _ = write!(
                    self.out,
                    "<path d=\"{}\" fill=\"none\" stroke=\"transparent\" stroke-width=\"12\"/>",
                    escape(d)
                );
            }
        }

        let _ = write!(self.out, "<{name}");
        for (key, value) in &attrs {
            if let Some(value) = self.attribute(&name, key, value, label) {
                let _ = write!(self.out, " {key}=\"{}\"", escape(&value));
            }
        }
        if name == "g"
            && let Some(mark) = value("data-index")
                .and_then(|v| v.parse::<usize>().ok())
                .and_then(|i| self.groups.get(i))
        {
            self.out.push_str(" class=\"node\"");
            if self.marks.notes {
                self.out.push_str(" tabindex=\"0\"");
            }
            push_mark(&mut self.out, mark, self.marks.notes);
        }
        if name == "rect" && label_of.is_some() {
            let _ = write!(self.out, " fill=\"{EDGE_LABEL_FILL}\" stroke=\"none\"");
        }
        if let Some(mark) = label_of {
            push_mark(&mut self.out, mark, self.marks.notes);
        }
        if empty {
            self.out.push_str("/>");
            if path_of.is_some() {
                self.out.push_str("</g>");
            }
            self.end_top(top);
        } else {
            self.out.push('>');
            self.open.push(Open {
                name,
                group: path_of.is_some(),
                label,
                top,
            });
        }
        Ok(())
    }

    /// The value that an attribute keeps, or `None` when it is removed.
    fn attribute(&self, element: &str, key: &str, value: &str, label: bool) -> Option<String> {
        if !allowed_attribute(key) || matches!(key, "data-at" | "data-q") {
            return None;
        }
        if key == "id" {
            return self
                .ids
                .contains(value)
                .then(|| format!("{}{value}", self.prefix));
        }
        if key == "font-family" {
            return Some(FONT.to_owned());
        }
        let label_rect = label && element == "rect";
        if label_rect && (key == "fill" || key.starts_with("fill-") || key.starts_with("stroke")) {
            return None;
        }
        if label && element == "text" && key == "fill" {
            return Some(EDGE_LABEL_TEXT.to_owned());
        }
        if value.contains("url(") {
            return self.local_url(value);
        }
        // A color of the theme becomes its variable, so the diagram follows the page theme.
        if (key == "fill" || key == "stroke")
            && let Some(var) = theme::var(value)
        {
            return Some(var.to_owned());
        }
        Some(value.to_owned())
    }

    /// Rewrites `url(#id)` to the prefixed id. Each other `url(` removes the attribute.
    fn local_url(&self, value: &str) -> Option<String> {
        let id = value.trim().strip_prefix("url(#")?.strip_suffix(')')?;
        self.ids
            .contains(id)
            .then(|| format!("url(#{}{id})", self.prefix))
    }

    fn end(&mut self) {
        let Some(open) = self.open.pop() else {
            return;
        };
        if open.name == "svg" && self.open.is_empty() {
            self.group_nodes();
        }
        let _ = write!(self.out, "</{}>", open.name);
        if open.group {
            self.out.push_str("</g>");
        }
        self.end_top(open.top);
    }

    /// Sets the end of a top-level element.
    fn end_top(&mut self, top: Option<usize>) {
        if let Some(t) = top.and_then(|i| self.tops.get_mut(i)) {
            t.end = self.out.len();
        }
    }

    /// Puts the elements of each node with an address into a `<g class="node">` with its mark,
    /// and writes the colors of the node into them (see [`super::colors::Paint::apply`]).
    fn group_nodes(&mut self) {
        // The runs come last node first, so each insert is behind the next one.
        for run in shape::runs(&self.tops, self.marks.nodes) {
            let Some(mark) = self.marks.nodes.get(run.node).and_then(|n| n.mark.as_ref()) else {
                continue;
            };
            let (Some(first), Some(last)) = (self.tops.get(run.first), self.tops.get(run.last))
            else {
                continue;
            };
            let (start, end) = (first.start, last.end);
            let Some(paint) = self.marks.nodes.get(run.node).map(|n| &n.paint) else {
                continue;
            };
            let mut group = String::from("<g class=\"node\"");
            push_mark(&mut group, mark, self.marks.notes);
            group.push('>');
            group.push_str(&paint.apply(&self.out[start..end]));
            group.push_str("</g>");
            self.out.replace_range(start..end, &group);
        }
    }
}

/// Writes ` data-at="..." data-q="..."`. An empty quote is left out.
/// A page without notes gets neither.
fn push_mark(out: &mut String, mark: &Mark, notes: bool) {
    if !notes {
        return;
    }
    let _ = write!(out, " data-at=\"{}\"", escape(&mark.at));
    if !mark.q.is_empty() {
        let _ = write!(out, " data-q=\"{}\"", escape(&mark.q));
    }
}

#[cfg(test)]
mod tests;

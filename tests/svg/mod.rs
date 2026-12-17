//! Reads the elements of a cleaned SVG for the diagram tests.

use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

/// 1 SVG element: the name, the decoded attributes and the depth in the tree.
pub struct Element {
    /// The element name, for example `rect`.
    pub name: String,
    /// The attributes in source order.
    pub attrs: Vec<(String, String)>,
    /// The count of open parent elements. The `<svg>` element has depth 0.
    pub depth: usize,
}

impl Element {
    /// The value of the attribute `name`, or an empty text.
    pub fn get(&self, name: &str) -> &str {
        self.attrs
            .iter()
            .find(|(n, _)| n == name)
            .map_or("", |(_, v)| v.as_str())
    }

    /// The number in the attribute `name`.
    pub fn num(&self, name: &str) -> f64 {
        self.get(name)
            .parse()
            .unwrap_or_else(|e| panic!("{name}={:?}: {e}", self.get(name)))
    }
}

/// All elements of 1 SVG in document order. The SVG must be well-formed.
pub fn elements(svg: &str) -> Vec<Element> {
    let mut reader = Reader::from_str(svg);
    let mut out = Vec::new();
    let mut depth = 0;
    loop {
        let event = reader
            .read_event()
            .unwrap_or_else(|e| panic!("{e} in {svg}"));
        let (e, open) = match event {
            Event::Eof => break,
            Event::End(_) => {
                depth -= 1;
                continue;
            }
            Event::Start(e) => (e, true),
            Event::Empty(e) => (e, false),
            _ => continue,
        };
        let attrs = e
            .attributes()
            .map(|a| {
                let a = a.expect("a well-formed attribute");
                let value = a
                    .normalized_value(XmlVersion::Implicit1_0)
                    .expect("a decoded value");
                (
                    String::from_utf8_lossy(a.key.as_ref()).into_owned(),
                    value.into_owned(),
                )
            })
            .collect();
        out.push(Element {
            name: String::from_utf8_lossy(e.name().as_ref()).into_owned(),
            attrs,
            depth,
        });
        if open {
            depth += 1;
        }
    }
    out
}

/// The elements inside each `<g class="node">` group whose address ends with `/node:<id>`,
/// in order. A participant of a sequence diagram has 2 groups: the top and the bottom box.
pub fn node_groups<'a>(list: &'a [Element], id: &str) -> Vec<&'a [Element]> {
    let end = format!("/node:{id}");
    list.iter()
        .enumerate()
        .filter(|(_, e)| e.name == "g" && e.get("data-at").ends_with(&end))
        .map(|(i, g)| {
            let rest = &list[i + 1..];
            let len = rest
                .iter()
                .position(|e| e.depth <= g.depth)
                .unwrap_or(rest.len());
            &rest[..len]
        })
        .collect()
}

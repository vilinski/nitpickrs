//! The addresses of the nodes and edges of a diagram.
//!
//! A node is `<diagram block>/node:<Mermaid id>`.
//! An edge is `<diagram block>/edge:<from>-><to>`.
//! The second edge of the same pair gets `#2`, the third `#3`, and so on, in source order.

use std::collections::HashMap;

/// The Mermaid name of the start and the end state.
pub const STATE_END: &str = "[*]";

/// The Mermaid name of a node id of the crate.
///
/// The crate calls the start and the end state `__start_*__` and `__end_*__`.
/// Mermaid writes both as `[*]`.
#[must_use]
pub fn name(id: &str) -> &str {
    if id.starts_with("__start_") || id.starts_with("__end_") {
        STATE_END
    } else {
        id
    }
}

/// The address of a node, or `None` for `[*]`, which gets no address.
#[must_use]
pub fn node(block: &str, id: &str) -> Option<String> {
    let name = name(id);
    (name != STATE_END).then(|| format!("{block}/node:{name}"))
}

/// Tells if an address is a node or an edge of a diagram.
#[must_use]
pub fn is_part(at: &str) -> bool {
    at.rsplit_once("/node:")
        .is_some_and(|(block, _)| is_diagram(block))
        || at
            .rsplit_once('/')
            .is_some_and(|(_, last)| last.starts_with("node:") || last.starts_with("edge:"))
}

/// Tells if an address is a whole diagram block, for example `h2:Design/diagram1`.
#[must_use]
pub fn is_diagram(at: &str) -> bool {
    if at.contains("/node:") || at.contains("/edge:") {
        return false;
    }
    let last = at.rsplit_once('/').map_or(at, |(_, last)| last);
    last.strip_prefix("diagram")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Counts the edges of each pair and gives each edge its address.
#[derive(Debug, Default)]
pub struct Edges {
    seen: HashMap<(String, String), usize>,
}

impl Edges {
    /// The address of the next edge from `from` to `to`, in source order.
    pub fn next(&mut self, block: &str, from: &str, to: &str) -> String {
        let (from, to) = (name(from), name(to));
        let n = self
            .seen
            .entry((from.to_owned(), to.to_owned()))
            .and_modify(|n| *n += 1)
            .or_insert(1);
        if *n == 1 {
            format!("{block}/edge:{from}->{to}")
        } else {
            format!("{block}/edge:{from}->{to}#{n}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_ends_are_named_like_mermaid() {
        assert_eq!(name("__start_root__"), "[*]");
        assert_eq!(name("__end_root__"), "[*]");
        assert_eq!(name("Idle"), "Idle");
        assert_eq!(node("d", "__start_root__"), None);
        assert_eq!(node("d", "Idle").as_deref(), Some("d/node:Idle"));
    }

    #[test]
    fn nodes_and_edges_are_parts() {
        assert!(is_part("h2:Design/diagram1/node:A"));
        assert!(is_part("diagram1/edge:A->B#2"));
        assert!(!is_part("h2:Design/diagram1"));
        assert!(!is_part("node:A"));
        assert!(!is_part("h2:Design/p1"));
        assert!(is_diagram("h2:Design/diagram1"));
        assert!(is_diagram("diagram12"));
        assert!(!is_diagram("diagram1/node:1:date/diagram2"));
        assert!(!is_diagram("h2:Design/diagram1/node:A"));
        assert!(!is_diagram("h2:Design/diagrams"));
        assert!(!is_diagram("h2:Design/p1"));
    }

    #[test]
    fn a_repeated_pair_gets_a_count() {
        let mut edges = Edges::default();
        assert_eq!(edges.next("d", "A", "B"), "d/edge:A->B");
        assert_eq!(edges.next("d", "B", "A"), "d/edge:B->A");
        assert_eq!(edges.next("d", "A", "B"), "d/edge:A->B#2");
        assert_eq!(edges.next("d", "A", "B"), "d/edge:A->B#3");
        assert_eq!(edges.next("d", "__start_x__", "A"), "d/edge:[*]->A");
    }
}

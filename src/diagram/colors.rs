//! The colors of the nodes.
//!
//! Each node gets a color scheme from its shape (see [`scheme`]).
//! The author of a diagram can set the fill, the border and the text color of a node with
//! `classDef`, `class`, `:::` and `style`.
//! An author color wins over the scheme, but only when it passes the check of [`color`].
//! The renderer never sees an author color: the cleaner writes it into the node group
//! (see [`Paint::apply`]).

use std::collections::HashMap;

use mermaid_rs_renderer::{DiagramKind, NodeShape};

use crate::page::escape;

/// The longest author color that the check accepts.
const MAX_COLOR: usize = 64;

/// The fill of a node shape after the cleaner.
const NODE_FILL: &str = " fill=\"var(--dg-nf)\"";
/// The border of a node shape after the cleaner.
const NODE_STROKE: &str = " stroke=\"var(--dg-ns)\"";
/// The color of a node text after the cleaner.
const NODE_TEXT: &str = " fill=\"var(--dg-tx)\"";

/// The color names of CSS. The check ignores the case.
const NAMES: [&str; 148] = [
    "aliceblue",
    "antiquewhite",
    "aqua",
    "aquamarine",
    "azure",
    "beige",
    "bisque",
    "black",
    "blanchedalmond",
    "blue",
    "blueviolet",
    "brown",
    "burlywood",
    "cadetblue",
    "chartreuse",
    "chocolate",
    "coral",
    "cornflowerblue",
    "cornsilk",
    "crimson",
    "cyan",
    "darkblue",
    "darkcyan",
    "darkgoldenrod",
    "darkgray",
    "darkgreen",
    "darkgrey",
    "darkkhaki",
    "darkmagenta",
    "darkolivegreen",
    "darkorange",
    "darkorchid",
    "darkred",
    "darksalmon",
    "darkseagreen",
    "darkslateblue",
    "darkslategray",
    "darkslategrey",
    "darkturquoise",
    "darkviolet",
    "deeppink",
    "deepskyblue",
    "dimgray",
    "dimgrey",
    "dodgerblue",
    "firebrick",
    "floralwhite",
    "forestgreen",
    "fuchsia",
    "gainsboro",
    "ghostwhite",
    "gold",
    "goldenrod",
    "gray",
    "green",
    "greenyellow",
    "grey",
    "honeydew",
    "hotpink",
    "indianred",
    "indigo",
    "ivory",
    "khaki",
    "lavender",
    "lavenderblush",
    "lawngreen",
    "lemonchiffon",
    "lightblue",
    "lightcoral",
    "lightcyan",
    "lightgoldenrodyellow",
    "lightgray",
    "lightgreen",
    "lightgrey",
    "lightpink",
    "lightsalmon",
    "lightseagreen",
    "lightskyblue",
    "lightslategray",
    "lightslategrey",
    "lightsteelblue",
    "lightyellow",
    "lime",
    "limegreen",
    "linen",
    "magenta",
    "maroon",
    "mediumaquamarine",
    "mediumblue",
    "mediumorchid",
    "mediumpurple",
    "mediumseagreen",
    "mediumslateblue",
    "mediumspringgreen",
    "mediumturquoise",
    "mediumvioletred",
    "midnightblue",
    "mintcream",
    "mistyrose",
    "moccasin",
    "navajowhite",
    "navy",
    "oldlace",
    "olive",
    "olivedrab",
    "orange",
    "orangered",
    "orchid",
    "palegoldenrod",
    "palegreen",
    "paleturquoise",
    "palevioletred",
    "papayawhip",
    "peachpuff",
    "peru",
    "pink",
    "plum",
    "powderblue",
    "purple",
    "rebeccapurple",
    "red",
    "rosybrown",
    "royalblue",
    "saddlebrown",
    "salmon",
    "sandybrown",
    "seagreen",
    "seashell",
    "sienna",
    "silver",
    "skyblue",
    "slateblue",
    "slategray",
    "slategrey",
    "snow",
    "springgreen",
    "steelblue",
    "tan",
    "teal",
    "thistle",
    "tomato",
    "turquoise",
    "violet",
    "wheat",
    "white",
    "whitesmoke",
    "yellow",
    "yellowgreen",
];

/// The color functions that the check accepts.
const FUNCTIONS: [&str; 4] = ["rgb", "rgba", "hsl", "hsla"];

/// Checks an author color and returns it as written, without the spaces around it.
///
/// The check accepts `#rgb`, `#rgba`, `#rrggbb` and `#rrggbbaa`, the functions `rgb()`,
/// `rgba()`, `hsl()` and `hsla()` with only digits, `.`, `%`, `,`, ` ` and `/` inside, and
/// the CSS color names. It returns `None` for each other value.
#[must_use]
pub fn color(value: &str) -> Option<&str> {
    let value = value.trim();
    if value.is_empty() || value.len() > MAX_COLOR {
        return None;
    }
    let ok = if let Some(hex) = value.strip_prefix('#') {
        [3, 4, 6, 8].contains(&hex.len()) && hex.chars().all(|c| c.is_ascii_hexdigit())
    } else if let Some((name, rest)) = value.split_once('(') {
        FUNCTIONS.iter().any(|f| f.eq_ignore_ascii_case(name))
            && rest.strip_suffix(')').is_some_and(arguments)
    } else {
        NAMES.iter().any(|n| n.eq_ignore_ascii_case(value))
    };
    ok.then_some(value)
}

/// Tells if the text in the brackets of a color function has a digit and only digits, `.`,
/// `%`, `,`, ` ` and `/`.
fn arguments(inner: &str) -> bool {
    inner.chars().any(|c| c.is_ascii_digit())
        && inner
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '%' | ',' | ' ' | '/'))
}

/// A color scheme of the palette in `assets/review.css`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scheme {
    /// The default scheme.
    #[default]
    Blue,
    /// The scheme of a cylinder.
    Green,
    /// The scheme of a diamond.
    Amber,
    /// The scheme of a stadium.
    Violet,
    /// The fifth scheme of the participants of a sequence diagram.
    Pink,
}

/// The order of the schemes of the participants of a sequence diagram.
const SEQUENCE: [Scheme; 5] = [
    Scheme::Blue,
    Scheme::Green,
    Scheme::Amber,
    Scheme::Violet,
    Scheme::Pink,
];

impl Scheme {
    /// The fill of a node, for example `var(--dg-bf)`.
    #[must_use]
    pub const fn fill(self) -> &'static str {
        match self {
            Self::Blue => "var(--dg-bf)",
            Self::Green => "var(--dg-gf)",
            Self::Amber => "var(--dg-af)",
            Self::Violet => "var(--dg-vf)",
            Self::Pink => "var(--dg-pf)",
        }
    }

    /// The border of a node, for example `var(--dg-bs)`.
    #[must_use]
    pub const fn stroke(self) -> &'static str {
        match self {
            Self::Blue => "var(--dg-bs)",
            Self::Green => "var(--dg-gs)",
            Self::Amber => "var(--dg-as)",
            Self::Violet => "var(--dg-vs)",
            Self::Pink => "var(--dg-ps)",
        }
    }
}

/// The scheme of a node.
///
/// A flowchart node gets its scheme from its shape. Each state is blue. The participant at
/// `index` of a sequence diagram gets blue, green, amber, violet, pink, and then the order
/// repeats.
#[must_use]
pub fn scheme(kind: DiagramKind, shape: NodeShape, index: usize) -> Scheme {
    match kind {
        DiagramKind::Flowchart => match shape {
            NodeShape::Cylinder => Scheme::Green,
            NodeShape::Diamond => Scheme::Amber,
            NodeShape::Stadium => Scheme::Violet,
            _ => Scheme::Blue,
        },
        DiagramKind::Sequence => SEQUENCE[index % SEQUENCE.len()],
        _ => Scheme::Blue,
    }
}

/// The checked author colors of a node. `None` keeps the color of the scheme.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Author {
    /// The fill.
    pub fill: Option<String>,
    /// The border.
    pub stroke: Option<String>,
    /// The text color.
    pub text: Option<String>,
}

impl Author {
    /// Sets each color of `other` that is set.
    fn merge(&mut self, other: &Self) {
        for (to, from) in [
            (&mut self.fill, &other.fill),
            (&mut self.stroke, &other.stroke),
            (&mut self.text, &other.text),
        ] {
            if from.is_some() {
                to.clone_from(from);
            }
        }
    }
}

/// Reads the declarations of a `classDef` or a `style`, for example
/// `fill:#f00,stroke:rgb(1,2,3),color:white`.
///
/// The split is at each comma outside of brackets. Only `fill`, `stroke` and `color` with a
/// value that passes [`color`] stay.
#[must_use]
pub fn declarations(text: &str) -> Author {
    let mut author = Author::default();
    let mut depth = 0_i32;
    let mut start = 0;
    let mut parts = Vec::new();
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    for part in parts {
        let Some((key, value)) = part.split_once(':') else {
            continue;
        };
        let to = match key.trim() {
            "fill" => &mut author.fill,
            "stroke" => &mut author.stroke,
            "color" => &mut author.text,
            _ => continue,
        };
        if let Some(value) = color(value) {
            *to = Some(value.to_owned());
        }
    }
    author
}

/// The checked author colors of each node id.
///
/// `classes` holds the classes of each node from `class` and `:::`, in source order.
/// The colors of the classes come first, then the colors of `style`.
#[must_use]
pub fn authors<S: std::hash::BuildHasher>(
    source: &str,
    classes: &HashMap<String, Vec<String>, S>,
) -> HashMap<String, Author> {
    let mut defs: HashMap<&str, Author> = HashMap::new();
    let mut styles: HashMap<&str, Author> = HashMap::new();
    for (keyword, names, rest) in statements(source) {
        let author = declarations(rest);
        let map = if keyword == "classDef" {
            &mut defs
        } else {
            &mut styles
        };
        for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            map.entry(name).or_default().merge(&author);
        }
    }
    let mut out: HashMap<String, Author> = HashMap::new();
    for (id, names) in classes {
        let author = out.entry(id.clone()).or_default();
        for def in names.iter().filter_map(|n| defs.get(n.as_str())) {
            author.merge(def);
        }
    }
    for (id, style) in styles {
        out.entry(id.to_owned()).or_default().merge(&style);
    }
    out.retain(|_, a| *a != Author::default());
    out
}

/// The `classDef` and `style` lines of a source: the keyword, the names and the declarations.
///
/// A line ends the statement, so a `;` inside the declarations makes the value fail the check.
/// One `;` at the end of the line is removed. Comments and front matter are skipped.
fn statements(source: &str) -> Vec<(&str, &str, &str)> {
    let mut out = Vec::new();
    let mut front = false;
    for line in source.lines() {
        let line = line.trim();
        if line == "---" {
            front = !front;
            continue;
        }
        if front || line.starts_with("%%") {
            continue;
        }
        let line = line.split_once("%%").map_or(line, |(l, _)| l).trim_end();
        let line = line.strip_suffix(';').unwrap_or(line);
        let mut parts = line.splitn(3, char::is_whitespace);
        let (Some(keyword), Some(names), Some(rest)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if matches!(keyword, "classDef" | "style") {
            out.push((keyword, names, rest.trim()));
        }
    }
    out
}

/// The colors of a node: its scheme and the colors of its author.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Paint {
    /// The scheme from the shape.
    pub scheme: Scheme,
    /// The checked author colors.
    pub author: Author,
}

impl Paint {
    /// Writes the colors into the SVG text of one node group.
    ///
    /// Fill, border and text are set one by one: the author color when there is one, else the
    /// color of the scheme. The text keeps `var(--dg-tx)` without an author color.
    #[must_use]
    pub fn apply(&self, group: &str) -> String {
        let attr = |key: &str, author: Option<&String>, scheme: &str| {
            let value = author.map_or_else(|| scheme.to_owned(), |c| escape(c));
            format!(" {key}=\"{value}\"")
        };
        let fill = attr("fill", self.author.fill.as_ref(), self.scheme.fill());
        let stroke = attr("stroke", self.author.stroke.as_ref(), self.scheme.stroke());
        let text = attr("fill", self.author.text.as_ref(), "var(--dg-tx)");
        group
            .replace(NODE_FILL, &fill)
            .replace(NODE_STROKE, &stroke)
            .replace(NODE_TEXT, &text)
    }
}

#[cfg(test)]
mod tests;

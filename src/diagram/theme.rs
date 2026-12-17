//! The fixed look of a diagram. It comes from `docs/design/review-diagram.html`.
//!
//! A `%%{init}%%` block in the source does not change it.
//! The renderer draws with the dark colors of the design. The cleaner then replaces each of
//! these colors by its `var(--dg-...)` name (see [`var`]), and `assets/review.css` gives each
//! name a value for the dark and the light theme.

use mermaid_rs_renderer::{LayoutConfig, Theme};

/// The font stack of the page. The cleaner writes it into each `font-family`.
pub const FONT: &str = "-apple-system, BlinkMacSystemFont, 'SF Pro Text', 'Segoe UI', Roboto, Helvetica, Arial, sans-serif";

/// The color of the text of an edge label.
pub const EDGE_LABEL_TEXT: &str = "var(--dg-lt)";

/// The fill of the box behind an edge label. It is the page background.
pub const EDGE_LABEL_FILL: &str = "var(--dg-lf)";

/// A font family that matches no system font.
///
/// With it, the crate does not load the system fonts and writes no font cache.
const NO_FONT: &str = "nitpickrs-no-font";

const PAGE: &str = "#080809";
const NODE_FILL: &str = "#232325";
const NODE_STROKE: &str = "#47474b";
const LINE: &str = "#77777b";
const TEXT: &str = "#d4d4d5";

/// Each color of the theme and the variable of the page that replaces it.
const VARS: [(&str, &str); 5] = [
    (PAGE, "var(--dg-pg)"),
    (NODE_FILL, "var(--dg-nf)"),
    (NODE_STROKE, "var(--dg-ns)"),
    (LINE, "var(--dg-ln)"),
    (TEXT, "var(--dg-tx)"),
];

/// The variable of the page for a color of the theme, or `None` for each other value.
///
/// The case of the hex digits does not matter.
#[must_use]
pub fn var(color: &str) -> Option<&'static str> {
    let color = color.trim();
    VARS.iter()
        .find(|(hex, _)| hex.eq_ignore_ascii_case(color))
        .map(|(_, name)| *name)
}

/// The theme of each diagram.
#[must_use]
pub fn theme() -> Theme {
    let mut t = Theme::modern();
    NO_FONT.clone_into(&mut t.font_family);
    t.font_size = 13.0;
    for color in [
        &mut t.primary_color,
        &mut t.secondary_color,
        &mut t.tertiary_color,
        &mut t.sequence_actor_fill,
        &mut t.sequence_note_fill,
        &mut t.sequence_activation_fill,
        &mut t.cluster_background,
    ] {
        NODE_FILL.clone_into(color);
    }
    for color in [
        &mut t.primary_border_color,
        &mut t.sequence_actor_border,
        &mut t.sequence_note_border,
        &mut t.sequence_activation_border,
        &mut t.cluster_border,
    ] {
        NODE_STROKE.clone_into(color);
    }
    for color in [&mut t.line_color, &mut t.sequence_actor_line] {
        LINE.clone_into(color);
    }
    for color in [&mut t.primary_text_color, &mut t.text_color] {
        TEXT.clone_into(color);
    }
    for color in [&mut t.edge_label_background, &mut t.background] {
        PAGE.clone_into(color);
    }
    t
}

/// The layout settings of each diagram.
///
/// The fast text metrics measure text without the system fonts.
#[must_use]
pub fn layout() -> LayoutConfig {
    LayoutConfig {
        fast_text_metrics: true,
        ..LayoutConfig::default()
    }
}

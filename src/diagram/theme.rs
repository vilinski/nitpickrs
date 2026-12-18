//! The fixed look of a diagram. It comes from `docs/design/review-diagram.html`.
//!
//! A `%%{init}%%` block in the source does not change it.
//! The renderer draws with the dark colors of the design. The cleaner then replaces each of
//! these colors by its `var(--dg-...)` name (see [`var`]), and `assets/review.css` gives each
//! name a value for the dark and the light theme.

use mermaid_rs_renderer::{DiagramKind, Layout, LayoutConfig, Theme, measure_svg_dimensions};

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

/// The font size of a flowchart and a state diagram, and the font size that the page shows
/// for each diagram type.
const FONT_SIZE: f32 = 13.0;

/// The font size of the layout of a sequence diagram.
///
/// A sequence diagram is wide, and the page scales it down into the block. The layout uses a
/// larger font, and [`frame`] sets the size of the SVG to `FONT_SIZE / SEQUENCE_FONT_SIZE` of
/// its view box. So the text shows at 13 px when the diagram fits into the block, and it
/// shrinks less when the diagram does not fit.
const SEQUENCE_FONT_SIZE: f32 = 16.0;

/// The margin left and right of a sequence diagram, in units of the layout.
///
/// The crate adds 50 units on each side. Most of it is empty.
const SEQUENCE_SIDE: f32 = 12.0;

/// The theme of a diagram of the type `kind`.
#[must_use]
pub fn theme(kind: DiagramKind) -> Theme {
    let mut t = Theme::modern();
    NO_FONT.clone_into(&mut t.font_family);
    t.font_size = if kind == DiagramKind::Sequence {
        SEQUENCE_FONT_SIZE
    } else {
        FONT_SIZE
    };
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

/// The SVG of `render_svg` with the frame of a sequence diagram: a narrow side margin, and a
/// size of `FONT_SIZE / SEQUENCE_FONT_SIZE` of the view box. Each other diagram stays as it is.
///
/// The SVG also stays as it is when its root element does not have the form that the crate
/// writes.
#[must_use]
pub fn frame(svg: String, layout: &Layout, config: &LayoutConfig) -> String {
    if layout.kind != DiagramKind::Sequence {
        return svg;
    }
    let dims = measure_svg_dimensions(layout, config, None);
    let old_root = format!(
        " width=\"{}\" height=\"{}\" viewBox=\"{} {} {} {}\"",
        dims.width,
        dims.height,
        dims.viewbox_x,
        dims.viewbox_y,
        dims.viewbox_width,
        dims.viewbox_height
    );
    let old_rect = format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"",
        dims.viewbox_x, dims.viewbox_y, dims.viewbox_width, dims.viewbox_height
    );
    let (Some(root), Some(rect)) = (svg.find(&old_root), svg.find(&old_rect)) else {
        return svg;
    };
    if rect < root {
        return svg;
    }
    let (left, width) = (-SEQUENCE_SIDE, layout.width + 2.0 * SEQUENCE_SIDE);
    let (top, height) = (dims.viewbox_y, dims.viewbox_height);
    let scale = FONT_SIZE / SEQUENCE_FONT_SIZE;
    let new_root = format!(
        " width=\"{}\" height=\"{}\" viewBox=\"{left} {top} {width} {height}\"",
        width * scale,
        height * scale
    );
    let new_rect = format!("<rect x=\"{left}\" y=\"{top}\" width=\"{width}\" height=\"{height}\"");
    let mut out = String::with_capacity(svg.len());
    out.push_str(&svg[..root]);
    out.push_str(&new_root);
    out.push_str(&svg[root + old_root.len()..rect]);
    out.push_str(&new_rect);
    out.push_str(&svg[rect + old_rect.len()..]);
    out
}

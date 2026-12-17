//! The review page follows the system color theme like the ask page.
//!
//! The colors are CSS variables. `assets/theme.css` holds the switch and the base colors of
//! both pages. Each page adds its own light and dark palette. These tests read the assets
//! from disk, so a missing `theme.css` is a test failure and not a build error.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use nitpickrs::diagram;
use nitpickrs::markdown;

const DARK: &str = "@media(prefers-color-scheme:dark)";

fn asset(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The palettes of a page: the light colors, the dark colors and the aliases.
#[derive(Default)]
struct Palette {
    light: BTreeMap<String, String>,
    dark: BTreeMap<String, String>,
    alias: BTreeMap<String, String>,
    /// The variables that are no color, for example the font `--mono`.
    other: BTreeMap<String, String>,
}

/// The declarations of the `:root` rule that starts at `body`.
fn declarations(body: &str) -> Vec<(String, String)> {
    let end = body.find('}').expect("end of :root");
    body[..end]
        .split(';')
        .filter_map(|d| d.split_once(':'))
        .filter(|(name, _)| name.starts_with("--"))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

/// Reads the `:root` rules of the style sheets in the order of the page. A later value
/// replaces an earlier one, as in the browser.
fn palette(sheets: &[&str]) -> Palette {
    let mut p = Palette::default();
    for sheet in sheets {
        for line in sheet.lines() {
            if let Some(rest) = line.strip_prefix(DARK) {
                let body = rest.strip_prefix("{:root{").expect("dark :root");
                p.dark.extend(declarations(body));
            } else if let Some(body) = line.strip_prefix(":root{") {
                for (name, value) in declarations(body) {
                    if value.starts_with("var(") {
                        p.alias.insert(name, value);
                    } else if name == "--mono" {
                        p.other.insert(name, value);
                    } else {
                        p.light.insert(name, value);
                    }
                }
            }
        }
    }
    p
}

fn review() -> Palette {
    palette(&[&asset("theme.css"), &asset("review.css")])
}

/// The names in `var(--name)` of a text.
fn used(text: &str) -> BTreeSet<String> {
    text.split("var(")
        .skip(1)
        .map(|rest| rest[..rest.find(')').expect("end of var(")].to_owned())
        .collect()
}

/// The hex colors of a text: `#` and 3, 4, 6 or 8 hex digits, then no letter or digit.
fn hex_colors(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (i, _) in text.match_indices('#') {
        let rest = &text[i + 1..];
        let len = rest
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
            .unwrap_or(rest.len());
        let word = &rest[..len];
        if [3, 4, 6, 8].contains(&word.len()) && word.chars().all(|c| c.is_ascii_hexdigit()) {
            out.push(format!("#{word}"));
        }
    }
    out
}

/// The text of the rule bodies, without the selectors, so that an id is not a color.
fn values(css: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in css.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ if depth > 0 => out.push(c),
            _ => {}
        }
    }
    out
}

fn diagrams() -> Vec<String> {
    let mut out: Vec<String> = ["flowchart", "sequence", "state"]
        .iter()
        .map(|kind| {
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/diagram_spike")
                .join(format!("{kind}.mmd"));
            let source = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            diagram::render(&source, "d", 1)
                .unwrap_or_else(|e| panic!("{kind}: {e:?}"))
                .svg
        })
        .collect();
    out.push(markdown::render(include_str!("fixtures/diagram.md")).html);
    out
}

#[test]
fn the_review_page_has_the_switch_of_the_theme_before_its_own_colors() {
    let doc = markdown::render("## A\n\npara\n");
    let html = nitpickrs::review::render("Plan", &doc, &[], 90, 240);
    assert!(html.contains("color-scheme:light dark"));
    assert!(html.contains(DARK));
    let theme = asset("theme.css");
    let at_theme = html
        .find(theme.trim_end())
        .expect("the page includes theme.css");
    let at_review = html.find("--bb:").expect("the review palette");
    assert!(at_theme < at_review, "review.css must come after theme.css");
}

#[test]
fn the_light_and_the_dark_palette_have_the_same_names() {
    for (page, p) in [
        ("review", review()),
        ("ask", palette(&[&asset("theme.css"), &asset("page.css")])),
    ] {
        let light: BTreeSet<_> = p.light.keys().collect();
        let dark: BTreeSet<_> = p.dark.keys().collect();
        assert_eq!(light, dark, "{page}");
        assert!(!light.is_empty(), "{page}");
    }
}

#[test]
fn each_variable_in_use_is_defined() {
    let p = review();
    let defined: BTreeSet<&String> = p
        .light
        .keys()
        .chain(p.dark.keys())
        .chain(p.alias.keys())
        .chain(p.other.keys())
        .collect();
    let mut all = used(&asset("review.css"));
    all.extend(used(&asset("review.js")));
    for svg in diagrams() {
        all.extend(used(&svg));
    }
    assert!(all.contains("--acc"), "{all:?}");
    assert!(all.contains("--dg-nf"), "{all:?}");
    for name in &all {
        assert!(defined.contains(name), "var({name}) has no value");
    }
}

#[test]
fn no_hex_color_stands_outside_the_palettes() {
    let css = asset("review.css");
    let rules: String = css
        .lines()
        .filter(|line| !line.starts_with(":root{") && !line.starts_with(DARK))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        hex_colors(&values(&rules)),
        Vec::<String>::new(),
        "review.css"
    );
    let js = asset("review.js");
    assert_eq!(hex_colors(&js), Vec::<String>::new(), "review.js");
    for svg in diagrams() {
        assert_eq!(hex_colors(&svg), Vec::<String>::new(), "diagram");
    }
}

/// The colors of the review page before the light theme. The dark theme keeps them all.
const OLD_DARK: [(&str, &str); 36] = [
    ("--bg", "#080809"),
    ("--fg", "#d4d4d5"),
    ("--line", "#262628"),
    ("--mut", "#939395"),
    ("--con", "#ff7b6b"),
    ("--bb", "#040405"),
    ("--br", "#09090b"),
    ("--sf", "#232325"),
    ("--hb", "#2c2c2e"),
    ("--bt", "#252527"),
    ("--se", "#505054"),
    ("--hv", "rgba(44,44,46,.22)"),
    ("--bd", "#242426"),
    ("--fb", "#28282a"),
    ("--ab", "#36363a"),
    ("--pb", "#18181a"),
    ("--tl", "#232325"),
    ("--eb", "#1b1b1d"),
    ("--cb", "#141416"),
    ("--tr", "#d0d0d1"),
    ("--tb", "#ccc"),
    ("--hd", "#ddd"),
    ("--hi", "#eee"),
    ("--dm", "#77777b"),
    ("--nm", "#7a7a7d"),
    ("--ph", "#88888b"),
    ("--ic", "#47474b"),
    ("--cd", "#c4bfd8"),
    ("--acc", "#56c5c7"),
    ("--rl", "#52bac0"),
    // The colors of the Mermaid renderer and of the edge labels.
    ("--dg-pg", "#080809"),
    ("--dg-nf", "#232325"),
    ("--dg-ns", "#47474b"),
    ("--dg-ln", "#77777b"),
    ("--dg-tx", "#d4d4d5"),
    ("--dg-lt", "#939395"),
];

fn resolve<'a>(p: &'a Palette, colors: &'a BTreeMap<String, String>, name: &str) -> &'a str {
    if let Some(value) = colors.get(name) {
        return value;
    }
    let alias = p
        .alias
        .get(name)
        .unwrap_or_else(|| panic!("{name} has no value"));
    let inner = alias
        .strip_prefix("var(")
        .and_then(|v| v.strip_suffix(')'))
        .expect("alias");
    resolve(p, colors, inner)
}

#[test]
fn the_dark_theme_keeps_each_old_color() {
    let p = review();
    for (name, old) in OLD_DARK {
        assert_eq!(resolve(&p, &p.dark, name), old, "{name}");
    }
    assert_eq!(resolve(&p, &p.dark, "--dg-lf"), "#080809");
    // Each dark color of the page is in the list, so no old color is left out.
    let listed: BTreeSet<&str> = OLD_DARK.iter().map(|(name, _)| *name).collect();
    for name in p.dark.keys() {
        assert!(listed.contains(name.as_str()), "{name}");
    }
}

#[test]
fn the_light_theme_has_its_own_colors() {
    let p = review();
    let differ = p
        .light
        .iter()
        .filter(|(name, value)| p.dark.get(*name) != Some(*value))
        .count();
    assert_eq!(differ, p.light.len(), "each light color differs from dark");
}

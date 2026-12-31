//! The review page follows the system color theme like the ask page.
//!
//! The colors are CSS variables. `assets/theme.css` holds the switch and the base colors of
//! both pages. Each page adds its own palette. A color is `light-dark(LIGHT,DARK)`: the
//! `color-scheme` of `html` selects one of them. The scheme follows the system (System), or
//! `data-theme` on `html` sets it (Light, Dark). These tests read the assets from disk, so a
//! missing `theme.css` is a test failure and not a build error.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use nitpickrs::diagram;
use nitpickrs::markdown;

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

/// The 2 arguments of `light-dark(LIGHT,DARK)`. The split is at the comma outside of
/// brackets, so `rgba(...)` stays whole.
fn light_dark(value: &str) -> Option<(String, String)> {
    let inner = value.strip_prefix("light-dark(")?.strip_suffix(')')?;
    let mut depth = 0;
    for (i, c) in inner.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => return Some((inner[..i].to_owned(), inner[i + 1..].to_owned())),
            _ => {}
        }
    }
    None
}

/// Reads the `:root` rules of the style sheets in the order of the page. A later value
/// replaces an earlier one, as in the browser.
fn palette(sheets: &[&str]) -> Palette {
    let mut p = Palette::default();
    for sheet in sheets {
        for body in sheet.lines().filter_map(|line| line.strip_prefix(":root{")) {
            for (name, value) in declarations(body) {
                if value.starts_with("var(") {
                    p.alias.insert(name, value);
                } else if name == "--mono" {
                    p.other.insert(name, value);
                } else {
                    let (light, dark) = light_dark(&value)
                        .unwrap_or_else(|| panic!("{name}: {value} is no light-dark()"));
                    p.light.insert(name.clone(), light);
                    p.dark.insert(name, dark);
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
    let doc = markdown::discussion::review("## A\n\npara\n").unwrap();
    let html = nitpickrs::review::render("Plan", &doc, 90, 240, None);
    assert!(html.contains(":root{color-scheme:light dark;"));
    let theme = asset("theme.css");
    let at_theme = html
        .find(theme.trim_end())
        .expect("the page includes theme.css");
    let at_review = html.find("--bb:").expect("the review palette");
    assert!(at_theme < at_review, "review.css must come after theme.css");
}

#[test]
fn system_light_and_dark_each_select_a_palette() {
    let theme = asset("theme.css");
    // System: the scheme of the system selects the colors, also when it changes.
    assert!(
        theme.starts_with(":root{color-scheme:light dark;"),
        "{theme}"
    );
    // Light and Dark: data-theme on html sets the scheme.
    assert!(theme.contains("[data-theme=light]{color-scheme:light}"));
    assert!(theme.contains("[data-theme=dark]{color-scheme:dark}"));
    // A later color-scheme on :root would replace the one of data-theme.
    for page in ["review.css", "page.css"] {
        let css = asset(page);
        assert!(!css.contains("color-scheme"), "{page}");
        assert!(!css.contains("prefers-color-scheme"), "{page}");
    }
    assert!(!theme.contains("prefers-color-scheme"));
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
    for name in ["theme.css", "review.js", "bridge.js"] {
        all.extend(used(&asset(name)));
    }
    for svg in diagrams() {
        all.extend(used(&svg));
    }
    assert!(all.contains("--acc"), "{all:?}");
    // A rectangle node has the default color blue.
    assert!(all.contains("--dg-bf"), "{all:?}");
    for name in &all {
        assert!(defined.contains(name), "var({name}) has no value");
    }
}

#[test]
fn no_hex_color_stands_outside_the_palettes() {
    for name in ["theme.css", "review.css"] {
        let css = asset(name);
        let rules: String = css
            .lines()
            .filter(|line| !line.starts_with(":root{"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(hex_colors(&values(&rules)), Vec::<String>::new(), "{name}");
    }
    for name in ["review.js", "bridge.js"] {
        assert_eq!(hex_colors(&asset(name)), Vec::<String>::new(), "{name}");
    }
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

/// The dark colors of the node schemes (color by meaning). They came after the light theme.
const NEW_DARK: [(&str, &str); 10] = [
    ("--dg-bf", "#15243a"),
    ("--dg-bs", "#4d8fe0"),
    ("--dg-gf", "#14301f"),
    ("--dg-gs", "#4cc267"),
    ("--dg-af", "#38290f"),
    ("--dg-as", "#e0a83a"),
    ("--dg-vf", "#271f3d"),
    ("--dg-vs", "#a585f0"),
    ("--dg-pf", "#3a1a24"),
    ("--dg-ps", "#f07595"),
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
    for (name, old) in OLD_DARK.iter().chain(&NEW_DARK) {
        assert_eq!(resolve(&p, &p.dark, name), *old, "{name}");
    }
    assert_eq!(resolve(&p, &p.dark, "--dg-lf"), "#080809");
    // Each dark color of the page is in the list, so no old color is left out.
    let listed: BTreeSet<&str> = OLD_DARK
        .iter()
        .chain(&NEW_DARK)
        .map(|(name, _)| *name)
        .collect();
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

/// The rules of `review.css` for the box of a task item: the selector and the declarations.
fn task_rules() -> Vec<(String, BTreeMap<String, String>)> {
    asset("review.css")
        .lines()
        .filter_map(|line| line.split_once('{'))
        .filter(|(selector, _)| selector.contains(".task"))
        .map(|(selector, body)| {
            let body = body.strip_suffix('}').expect("1 rule on 1 line");
            let decls = body
                .split(';')
                .filter_map(|d| d.split_once(':'))
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect();
            (selector.to_owned(), decls)
        })
        .collect()
}

fn task_rule(selector: &str) -> BTreeMap<String, String> {
    task_rules()
        .into_iter()
        .find(|(s, _)| s == selector)
        .unwrap_or_else(|| panic!("no rule {selector} in review.css"))
        .1
}

/// A property that paints a color.
fn paints(property: &str) -> bool {
    property.contains("color") || property == "background" || property == "border"
}

/// The color of a property of a rule, as the name of a page variable.
fn color_var(rule: &BTreeMap<String, String>, property: &str) -> String {
    let value = rule
        .get(property)
        .unwrap_or_else(|| panic!("no {property} in {rule:?}"));
    let names = used(value);
    assert_eq!(names.len(), 1, "{property}: {value}");
    names.into_iter().next().expect("1 name")
}

#[test]
fn the_task_box_takes_its_colors_from_the_page_variables() {
    let p = review();
    let rules = task_rules();
    assert!(rules.len() >= 4, "{rules:?}");
    let mut names = BTreeSet::new();
    for (selector, decls) in &rules {
        for (property, value) in decls.iter().filter(|(k, _)| paints(k)) {
            // Each word is a page variable or a word without a color: no fixed color value.
            let rest = value
                .split("var(")
                .map(|part| part.split_once(')').map_or(part, |(_, after)| after))
                .collect::<String>();
            for word in rest.split_whitespace() {
                assert!(
                    word == "solid" || word.ends_with("px") || word == "0",
                    "{selector} {property}: {value} has the fixed value {word}"
                );
            }
            names.extend(used(value));
        }
    }
    assert_eq!(
        names,
        ["--acc", "--bg", "--dm"].map(str::to_owned).into(),
        "the box uses the colors of the page"
    );
    for name in &names {
        let light = resolve(&p, &p.light, name);
        let dark = resolve(&p, &p.dark, name);
        assert!(light.starts_with('#') && dark.starts_with('#'), "{name}");
        assert_ne!(light, dark, "{name} has a light and a dark value");
    }
}

#[test]
fn the_checked_box_differs_from_the_empty_box() {
    let p = review();
    let empty = task_rule(".task");
    let checked = task_rule(".task[aria-checked=true]");
    let tick = task_rule(".task[aria-checked=true]::before");
    assert!(
        !empty.contains_key("background"),
        "the empty box has no fill"
    );
    let line = color_var(&empty, "border");
    let fill = color_var(&checked, "background");
    assert_eq!(color_var(&checked, "border-color"), fill);
    assert_eq!(tick.get("content").map(String::as_str), Some("\"\""));
    let mark = color_var(&tick, "border");
    for colors in [&p.light, &p.dark] {
        let [line, fill, mark] = [&line, &fill, &mark].map(|n| resolve(&p, colors, n));
        assert_ne!(
            line, fill,
            "the checked box has another color than the empty box"
        );
        assert_ne!(mark, fill, "the tick stands out from the fill");
    }
    // The box replaces the dot of the list item.
    assert!(
        asset("review.css").contains("li:has(>.task,>p>.task)::before{content:none}"),
        "the dot of a task item is hidden"
    );
}

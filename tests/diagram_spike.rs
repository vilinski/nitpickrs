//! Spike: stable keys for the nodes and edges of Mermaid diagrams (step 1 of the plan).
//!
//! The test renders 3 fixtures and their edited copies with `mermaid-rs-renderer`.
//! It tries 3 ways to give each node and edge a key, and asserts what each way gives.
//! When the crate changes its output, the test fails, and the result in the plan is old.
//!
//! The crate writes a font cache under `$XDG_CACHE_HOME`. So only a child process renders,
//! with an empty temporary `HOME` and `XDG_CACHE_HOME`. Run with `--nocapture` to see the report.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use mermaid_rs_renderer::{LayoutConfig, Theme, compute_layout, parse_mermaid, render_svg};
use serde_json::{Value, json};

/// The address of the code block in the review page.
const BLOCK: &str = "diagram1";
/// The diagram types of the fixtures.
const TYPES: [&str; 3] = ["flowchart", "sequence", "state"];
/// Tells the child process where to write the rendered fixtures.
const OUT_VAR: &str = "NITPICKRS_DIAGRAM_SPIKE_OUT";

fn names() -> Vec<String> {
    TYPES
        .iter()
        .flat_map(|t| [(*t).to_string(), format!("{t}.edited")])
        .collect()
}

fn fixture(name: &str) -> String {
    fixture_text(&format!("{name}.mmd"))
}

fn fixture_text(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/diagram_spike")
        .join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The child process: renders each fixture and writes the SVG and the layout as JSON.
#[test]
fn child_renders_fixtures() {
    let Some(out) = std::env::var_os(OUT_VAR) else {
        return;
    };
    for name in names() {
        let parsed = parse_mermaid(&fixture(&name)).unwrap();
        let (theme, config) = (Theme::modern(), LayoutConfig::default());
        let layout = compute_layout(&parsed.graph, &theme, &config);
        let svg = render_svg(&layout, &theme, &config);
        let nodes: Vec<Value> = layout.nodes.values().map(|n| {
            json!({"id": n.id, "label": n.label.lines.join(" "), "x": n.x, "y": n.y, "w": n.width, "h": n.height})
        }).collect();
        let edges: Vec<Value> = layout
            .edges
            .iter()
            .map(|e| {
                let label = e
                    .label
                    .as_ref()
                    .map_or_else(String::new, |l| l.lines.join(" "));
                json!({"from": e.from, "to": e.to, "label": label, "start": e.points.first()})
            })
            .collect();
        let dump = json!({"svg": svg, "nodes": nodes, "edges": edges});
        std::fs::write(
            Path::new(&out).join(format!("{name}.json")),
            dump.to_string(),
        )
        .unwrap();
    }
}

/// A node or an edge of the layout, with the key that the patch way gives it.
#[derive(Debug, Clone)]
struct Item {
    key: Option<String>,
    label: String,
    /// The node box (`x y w h`), or the first point of the edge path.
    geometry: Vec<f64>,
    /// The position in the edge list, the `N` of the SVG id `edge-N`.
    edge: Option<usize>,
}

struct Diagram {
    svg: String,
    items: Vec<Item>,
}

struct Run {
    diagrams: BTreeMap<String, Diagram>,
    files: Vec<String>,
}

fn run() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("diagram-spike-{}", std::process::id()));
        let (home, cache, out) = (root.join("home"), root.join("cache"), root.join("out"));
        let _ = std::fs::remove_dir_all(&root);
        for dir in [&home, &cache, &out] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let exe = std::env::current_exe().unwrap();
        let status = Command::new(exe)
            .args(["--exact", "child_renders_fixtures", "--test-threads=1"])
            .env("HOME", &home)
            .env("XDG_CACHE_HOME", &cache)
            .env(OUT_VAR, &out)
            .status()
            .unwrap();
        assert!(status.success(), "the child process failed");
        let mut files = Vec::new();
        list_files(&root, &home, &mut files);
        list_files(&root, &cache, &mut files);
        files.sort();
        let diagrams = names()
            .into_iter()
            .map(|name| {
                let text = std::fs::read_to_string(out.join(format!("{name}.json"))).unwrap();
                let diagram = diagram(&name, &serde_json::from_str(&text).unwrap());
                (name, diagram)
            })
            .collect();
        let _ = std::fs::remove_dir_all(&root);
        Run { diagrams, files }
    })
}

fn list_files(root: &Path, dir: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            list_files(root, &path, out);
        } else {
            let size = path.metadata().unwrap().len();
            let rel = path.strip_prefix(root).unwrap().display();
            out.push(format!("{rel} ({size} bytes)"));
        }
    }
}

/// Mermaid writes the start and the end state as `[*]`; the crate calls them `__start_*__`.
fn state_name(id: &str) -> Option<&str> {
    (id.starts_with("__start_") || id.starts_with("__end_")).then_some("[*]")
}

/// Reads the dump of the child, and gives each item its key from the parser of the crate.
fn diagram(name: &str, dump: &Value) -> Diagram {
    let parsed = parse_mermaid(&fixture(name)).unwrap().graph;
    let text = |v: &Value| v.as_str().unwrap().to_string();
    let num = |v: &Value| v.as_f64().unwrap();
    let mut items = Vec::new();
    for n in dump["nodes"].as_array().unwrap() {
        let id = text(&n["id"]);
        assert!(parsed.nodes.contains_key(&id), "{name}: layout node {id}");
        items.push(Item {
            key: state_name(&id)
                .is_none()
                .then(|| format!("{BLOCK}/node:{id}")),
            label: text(&n["label"]),
            geometry: ["x", "y", "w", "h"].iter().map(|k| num(&n[k])).collect(),
            edge: None,
        });
    }
    let edges = dump["edges"].as_array().unwrap();
    assert_eq!(edges.len(), parsed.edges.len(), "{name}: edge count");
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for (i, (e, p)) in edges.iter().zip(&parsed.edges).enumerate() {
        // The patch takes the key from the parser, so the layout must keep the parser order.
        assert_eq!(
            (text(&e["from"]), text(&e["to"])),
            (p.from.clone(), p.to.clone())
        );
        let end = |id: &str| state_name(id).unwrap_or(id).to_string();
        let pair = format!("{}->{}", end(&p.from), end(&p.to));
        let count = seen.entry(pair.clone()).or_default();
        *count += 1;
        let suffix = if *count > 1 {
            format!("#{count}")
        } else {
            String::new()
        };
        items.push(Item {
            key: Some(format!("{BLOCK}/edge:{pair}{suffix}")),
            label: text(&e["label"]),
            geometry: e["start"].as_array().unwrap().iter().map(num).collect(),
            edge: Some(i),
        });
    }
    Diagram {
        svg: text(&dump["svg"]),
        items,
    }
}

/// One element of an SVG: the name, the attributes and the text directly after the start tag.
struct Element {
    name: String,
    attrs: BTreeMap<String, String>,
    text: String,
}

/// A small reader for the flat SVG of the crate: no comments, no CDATA, quoted attributes.
fn elements(svg: &str) -> Vec<Element> {
    let mut out = Vec::new();
    for chunk in svg.split('<').skip(1) {
        let (tag, text) = chunk.split_once('>').unwrap();
        if tag.starts_with('/') {
            continue;
        }
        let tag = tag.trim_end_matches('/');
        let (name, mut rest) = tag.split_once(' ').unwrap_or((tag, ""));
        let mut attrs = BTreeMap::new();
        while let Some((key, after)) = rest.split_once("=\"") {
            let (value, next) = after.split_once('"').unwrap();
            attrs.insert(key.trim().to_string(), value.to_string());
            rest = next;
        }
        out.push(Element {
            name: name.to_string(),
            attrs,
            text: text.to_string(),
        });
    }
    out
}

/// Way 1: the ids that the crate writes into the SVG.
fn crate_id(d: &Diagram, item: &Item) -> Option<String> {
    let ids: Vec<String> = elements(&d.svg)
        .into_iter()
        .filter_map(|e| e.attrs.get("id").cloned())
        .collect();
    match item.edge {
        Some(i) => ids.iter().find(|id| **id == format!("edge-{i}")).cloned(),
        // A node has an id only when an SVG id names its Mermaid id or its label.
        None => ids
            .into_iter()
            .find(|id| item.key.as_ref().is_some_and(|k| k.ends_with(id.as_str()))),
    }
}

/// Way 2: the label text in the SVG, when it names only 1 item of the diagram.
fn label_key(d: &Diagram, item: &Item) -> Option<String> {
    let same = d.items.iter().filter(|i| i.label == item.label).count();
    let in_svg = elements(&d.svg).iter().any(|e| e.text == item.label);
    (!item.label.is_empty() && same == 1 && in_svg).then(|| item.label.clone())
}

/// Way 3: nitpickrs adds `data-key` from the parser and the layout of the crate.
/// It sets the attribute on `path#edge-N` and adds a transparent `rect` over each node.
fn patch(d: &Diagram) -> String {
    let mut svg = d.svg.clone();
    let mut rects = String::new();
    for item in &d.items {
        let Some(key) = &item.key else { continue };
        let key = escape(key);
        if let Some(i) = item.edge {
            let id = format!("<path id=\"edge-{i}\" ");
            assert_eq!(svg.matches(&id).count(), 1, "{id}");
            svg = svg.replace(&id, &format!("{id}data-key=\"{key}\" "));
        } else if let [x, y, w, h] = item.geometry[..] {
            let _ = write!(
                rects,
                "<rect data-key=\"{key}\" x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"transparent\"/>"
            );
        }
    }
    svg.replace("</svg>", &format!("{rects}</svg>"))
}

/// Escapes a value for an SVG attribute: a key has `>` in it.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Checks that the layout item is the SVG element that the patch marks.
fn patch_key(d: &Diagram, item: &Item) -> Option<String> {
    let svg = elements(&d.svg);
    let near = |a: &str, b: f64| a.parse::<f64>().is_ok_and(|a| (a - b).abs() < 0.6);
    if let Some(i) = item.edge {
        let path = svg
            .iter()
            .find(|e| e.attrs.get("id") == Some(&format!("edge-{i}")))?;
        let start = path.attrs["d"].trim_start_matches("M ").split(' ').next()?;
        let (x, y) = start.split_once(',')?;
        assert!(
            near(x, item.geometry[0]) && near(y, item.geometry[1]),
            "edge-{i} start"
        );
    } else if item.key.is_some() {
        let cx = item.geometry[0] + item.geometry[2] / 2.0;
        let label = svg
            .iter()
            .any(|e| e.name == "tspan" && e.text == item.label && near(&e.attrs["x"], cx));
        assert!(label, "no label {:?} at x {cx}", item.label);
    }
    let patched = elements(&patch(d));
    let found = patched.iter().filter_map(|e| e.attrs.get("data-key"));
    let key = item.key.as_deref().map(escape);
    found
        .into_iter()
        .find(|k| Some(*k) == key.as_ref())
        .cloned()
}

type Way = fn(&Diagram, &Item) -> Option<String>;
const WAYS: [(&str, Way); 3] = [
    ("crate ids", crate_id),
    ("label text", label_key),
    ("patch", patch_key),
];

/// The lines of `expected.txt` of 1 kind, without the kind: `<name>: <value>`.
fn expected(kind: &str) -> Vec<String> {
    let prefix = format!("{kind} ");
    fixture_text("expected.txt")
        .lines()
        .filter_map(|l| l.strip_prefix(&prefix).map(str::to_string))
        .collect()
}

/// The keys of the items that the edit does not change, by hand.
fn kept(ty: &str) -> Vec<String> {
    let line = expected("kept")
        .into_iter()
        .find(|l| l.starts_with(&format!("{ty}: ")));
    let line = line.unwrap_or_else(|| panic!("no kept line for {ty}"));
    line.split(' ').skip(1).map(str::to_string).collect()
}

fn find<'a>(d: &'a Diagram, key: &str) -> &'a Item {
    let key = format!("{BLOCK}/{key}");
    let mut found = d
        .items
        .iter()
        .filter(|i| i.key.as_deref() == Some(key.as_str()));
    let item = found.next().unwrap_or_else(|| panic!("no item {key}"));
    assert!(found.next().is_none(), "2 items {key}");
    item
}

/// Counts the kept nodes and edges that have the same key before and after the edit.
fn judge(ty: &str, way: Way) -> String {
    let before = &run().diagrams[ty];
    let after = &run().diagrams[&format!("{ty}.edited")];
    let (mut nodes, mut edges) = ((0, 0), (0, 0));
    for key in kept(ty) {
        let (a, b) = (find(before, &key), find(after, &key));
        let same = way(before, a).is_some_and(|k| Some(k) == way(after, b));
        let count = if a.edge.is_some() {
            &mut edges
        } else {
            &mut nodes
        };
        count.0 += usize::from(same);
        count.1 += 1;
    }
    let pass = nodes.0 == nodes.1 && edges.0 == edges.1;
    let verdict = if pass { "pass" } else { "fail" };
    format!(
        "{verdict}: nodes {}/{}, edges {}/{}",
        nodes.0, nodes.1, edges.0, edges.1
    )
}

fn keys(d: &Diagram) -> Vec<String> {
    let prefix = format!("{BLOCK}/");
    let all = d.items.iter().filter_map(|i| i.key.as_deref());
    all.map(|k| k.trim_start_matches(&prefix).to_string())
        .collect()
}

#[test]
fn keys_of_the_patch_way() {
    let found: Vec<String> = names()
        .into_iter()
        .map(|name| format!("{name}: {}", keys(&run().diagrams[&name]).join(" ")))
        .collect();
    for line in &found {
        eprintln!("keys {line}");
    }
    assert_eq!(found, expected("keys"));
}

#[test]
fn result_of_each_way() {
    let mut found = Vec::new();
    for ty in TYPES {
        for (way, f) in WAYS {
            found.push(format!("{ty} / {way}: {}", judge(ty, f)));
        }
    }
    for line in &found {
        eprintln!("way {line}");
    }
    assert_eq!(found, expected("way"));
}

#[test]
fn nodes_have_no_svg_id_and_edge_ids_are_positions() {
    for (name, d) in &run().diagrams {
        let ids: Vec<String> = elements(&d.svg)
            .into_iter()
            .filter_map(|e| e.attrs.get("id").cloned())
            .filter(|id| !id.starts_with("arrow-"))
            .collect();
        let edges = d.items.iter().filter(|i| i.edge.is_some()).count();
        let positions: Vec<String> = (0..edges).map(|i| format!("edge-{i}")).collect();
        assert_eq!(ids, positions, "{name}");
    }
}

#[test]
fn svg_elements_and_attributes() {
    let mut seen: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for d in run().diagrams.values() {
        for e in elements(&d.svg) {
            seen.entry(e.name).or_default().extend(e.attrs.into_keys());
        }
    }
    let found: Vec<String> = seen
        .iter()
        .map(|(name, attrs)| {
            format!(
                "{name}: {}",
                attrs.iter().cloned().collect::<Vec<_>>().join(" ")
            )
        })
        .collect();
    for line in &found {
        eprintln!("{line}");
    }
    assert_eq!(found, expected("svg"));
}

#[test]
fn files_written_at_run_time() {
    let files = &run().files;
    for file in files {
        eprintln!("written: {file}");
    }
    // Only the font cache, a copy of 1 system font with its face index, and nothing in HOME.
    assert!(files.len() <= 2, "{files:?}");
    for file in files {
        let rest = file
            .strip_prefix("cache/mmdr/font-cache/")
            .unwrap_or_else(|| panic!("{file}"));
        let name = rest.split(' ').next().unwrap();
        let (hash, ext) = name.split_once('.').unwrap();
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()), "{file}");
        assert!(ext == "font" || ext == "meta", "{file}");
    }
}

//! Live tests of the theme menu (themeswitch#01) on the `ask` and the `review` page.
//!
//! The first run clicks the gear and then Light, Dark, System and Dark by script. After each
//! choice it records the theme attribute of `html`, the stored value and the computed colors of
//! the body, and on the review page of a blue node, a green cylinder, a node with author colors,
//! an edge label and a dot.
//! It also checks that the choice keeps the state of the page, so no reload happened.
//! The second run reports the theme at the start of a new page, and then it sets the stored value
//! back to the value before the first run, because a file page may share its storage with the
//! pages of the owner.
//!
//! The test covers agterm only. It does not cover ngterm.

use serde_json::{Value, json};

use super::assert_no_session_left;
use super::harness::{Ask, Live};
use super::parse_report;
use super::review::{assert_closed, notes, output};
use super::review_diagram::{AUTHOR, DARK, LIGHT};

/// The choices of the first run, with the expected attribute and the expected stored value.
const STEPS: [(&str, Option<&str>, &str); 4] = [
    ("Light", Some("light"), "light"),
    ("Dark", Some("dark"), "dark"),
    ("System", None, ""),
    ("Dark", Some("dark"), "dark"),
];

/// The colors that the page must compute in Light and in Dark. The Dark colors are the colors
/// before the theme menu: they must not change.
struct Expected {
    /// The text color and the background of the body in Light, then in Dark.
    body: [(&'static str, &'static str); 2],
    /// The other probes of the page.
    probes: &'static [&'static str],
}

const ASK: Expected = Expected {
    body: [
        ("rgb(29, 29, 31)", "rgb(255, 255, 255)"),
        ("rgb(245, 245, 247)", "rgb(28, 28, 30)"),
    ],
    probes: &["card"],
};

const REVIEW: Expected = Expected {
    body: [
        ("rgb(29, 29, 31)", "rgb(245, 245, 247)"),
        ("rgb(212, 212, 213)", "rgb(4, 4, 5)"),
    ],
    // The author node has the same colors in both themes, so it is not in this list.
    probes: &["node", "cylinder", "edgeLabel", "dot"],
};

/// True when the page could not read the storage. The agterm overlay of a file page throws a
/// `SecurityError` on each access to `localStorage`.
fn no_storage(stored: &Value) -> bool {
    stored.as_str().is_some_and(|s| s.starts_with("error:"))
}

/// The name of the menu item that matches a theme attribute.
fn name_of(theme: &Value) -> &'static str {
    match theme.as_str() {
        Some("light") => "Light",
        Some("dark") => "Dark",
        _ => "System",
    }
}

/// Checks the steps of the first run and the colors in the 3 modes.
fn assert_first_run(r: &Value, want: &Expected) {
    assert_eq!(
        r["closedAtStart"], true,
        "the menu is open at the start: {r}"
    );
    // Without a storage, the menu must still work: each step reads an error, not a value.
    let failing = no_storage(&r["stored"]);
    let mut before = name_of(&r["start"]);
    let steps = r["steps"].as_array().map_or(&[][..], Vec::as_slice);
    assert_eq!(steps.len(), STEPS.len(), "wrong steps: {r}");
    for (step, (name, theme, stored)) in steps.iter().zip(STEPS) {
        assert_eq!(step["name"], name, "{r}");
        assert_eq!(
            step["opened"], true,
            "a click on the gear did not open the menu: {step}"
        );
        assert_eq!(
            step["checkedOnOpen"],
            json!([before]),
            "the menu does not check the current choice: {step}"
        );
        assert_eq!(
            step["closed"], true,
            "a choice did not close the menu: {step}"
        );
        assert_eq!(step["theme"], json!(theme), "wrong data-theme: {step}");
        if failing {
            assert!(no_storage(&step["stored"]), "the storage came back: {step}");
        } else {
            assert_eq!(step["stored"], stored, "wrong stored value: {step}");
        }
        before = name;
    }
    let look = &r["look"];
    for (mode, (fg, bg)) in ["Light", "Dark"].into_iter().zip(want.body) {
        let body = &look[mode]["body"];
        assert_eq!(body["color"], fg, "the text color in {mode}: {r}");
        assert_eq!(body["background"], bg, "the background in {mode}: {r}");
    }
    for probe in want.probes {
        let (light, dark) = (&look["Light"][probe], &look["Dark"][probe]);
        assert!(!light.is_null(), "no {probe} in the page: {r}");
        assert_ne!(
            light, dark,
            "{probe} has the same colors in Light and Dark: {r}"
        );
    }
    // System follows the system theme.
    let system = if r["systemDark"] == true {
        "Dark"
    } else {
        "Light"
    };
    assert_eq!(
        look["System"], look[system],
        "System does not look like {system}: {r}"
    );
}

/// The fill and the stroke of a probe.
fn paint(probe: &Value) -> (&str, &str) {
    (
        probe["fill"].as_str().unwrap_or_default(),
        probe["stroke"].as_str().unwrap_or_default(),
    )
}

/// The colors of the diagram: the blue node, the green cylinder, the node with author colors
/// and the dot are exactly the design colors. System has the colors of the system theme
/// (see [`assert_first_run`]).
fn assert_diagram(r: &Value) {
    for (mode, c) in [("Light", &LIGHT), ("Dark", &DARK)] {
        let look = &r["look"][mode];
        assert_eq!(paint(&look["node"]), c.plain, "blue node in {mode}: {r}");
        assert_eq!(
            paint(&look["cylinder"]),
            c.cylinder,
            "green cylinder in {mode}: {r}"
        );
        assert_eq!(paint(&look["author"]), AUTHOR, "author node in {mode}: {r}");
        assert_eq!(look["dot"]["fill"], c.accent, "dot in {mode}: {r}");
    }
}

/// The result of the second run: does the new page get the choice of the first run?
fn persisted(second: &Value, first: &Value) -> bool {
    if no_storage(&first["stored"]) {
        // Nothing was stored, so nothing must be set back.
        assert!(
            no_storage(&second["stored"]),
            "only the second page has a storage: {second}"
        );
        return false;
    }
    assert_eq!(
        second["restored"], first["stored"],
        "the second run did not set the stored value back: {second}"
    );
    let kept = second["stored"] == "dark";
    if kept {
        // The stored choice applies before the first paint, with the same colors.
        assert_eq!(
            second["start"], "dark",
            "the stored choice does not apply: {second}"
        );
        assert_eq!(
            second["look"]["body"], first["look"]["Dark"]["body"],
            "the stored Dark does not look like Dark: {second}"
        );
    }
    kept
}

/// The value that the second run must store again: the value before the first run.
/// "-" means no value. Without a storage, the second run only tries to remove the value.
fn original(first: &Value) -> String {
    match first["stored"].as_str() {
        Some(s) if !no_storage(&first["stored"]) => s.to_string(),
        _ => "-".to_string(),
    }
}

fn ask_report(a: &Ask, q1: &str) -> Value {
    let (report, answer) = parse_report(a);
    assert_eq!(
        a.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        a.stdout,
        a.stderr
    );
    assert_eq!(
        answer["q1"],
        json!([q1]),
        "wrong answer: {answer}\n{report}"
    );
    report
}

fn review_report(a: &Ask, count: usize) -> Value {
    let out = output(a, 0, "reviewed");
    let n = notes(&out);
    assert_eq!(n.len(), count, "wrong notes: {}", a.stdout);
    let last = n[count - 1]["note"].as_str().unwrap_or_default();
    serde_json::from_str(last).unwrap_or_else(|_| panic!("the last note is no report: {last}"))
}

#[test]
#[ignore = "needs a running agterm"]
fn ask_theme_menu_changes_the_colors_without_a_reload() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run(
        "ask",
        &session,
        super::FIXTURE,
        Some("theme:Dark"),
        &["--timeout", "30"],
    );
    let first = ask_report(&a, "postgres-table");
    eprintln!("live: {first}");
    assert_first_run(&first, &ASK);
    assert_eq!(first["kept"], true, "the chosen card is lost: {first}");
    assert_closed(&live, &session);

    let mode = format!("themeStored:{}", original(&first));
    let a = live.run(
        "ask",
        &session,
        super::FIXTURE,
        Some(&mode),
        &["--timeout", "30"],
    );
    let (second, _) = parse_report(&a);
    eprintln!("live: {second}");
    let kept = persisted(&second, &first);
    eprintln!("live: the second ask page gets the choice of the first: {kept}");
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

#[test]
#[ignore = "needs a running agterm"]
fn review_theme_menu_changes_the_colors_and_the_diagram_without_a_reload() {
    const FIXTURE: &str = "live-diagram-theme.md";
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run(
        "review",
        &session,
        FIXTURE,
        Some("theme:Dark"),
        &["--timeout", "40"],
    );
    let first = review_report(&a, 2);
    eprintln!("live: {first}");
    assert_first_run(&first, &REVIEW);
    assert_diagram(&first);
    assert_eq!(
        first["kept"],
        json!({ "card": true, "draft": "draft", "queue": 1, "dots": 1, "scrollY": true }),
        "a theme change lost the state of the page: {first}"
    );
    assert_closed(&live, &session);

    let mode = format!("themeStored:{}", original(&first));
    let a = live.run(
        "review",
        &session,
        FIXTURE,
        Some(&mode),
        &["--timeout", "40"],
    );
    let second = review_report(&a, 1);
    eprintln!("live: {second}");
    let kept = persisted(&second, &first);
    eprintln!("live: the second review page gets the choice of the first: {kept}");
    assert_closed(&live, &session);
    assert_no_session_left(&mut live);
}

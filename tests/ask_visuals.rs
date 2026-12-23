//! Tests of the context, the diagrams, the pictures and the several questions of `ask`.

#[path = "common/scenario.rs"]
mod scenario;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use nitpickrs::answer::parse_ask;
use nitpickrs::page::render;
use nitpickrs::question::{Question, parse, parse_in};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

fn tests() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn read(name: &str) -> String {
    fs::read_to_string(tests().join(name)).unwrap_or_else(|e| panic!("read {name}: {e}"))
}

fn questions(src: &str) -> Vec<Question> {
    parse(src).unwrap_or_else(|e| panic!("{e}\n{src}"))
}

/// The `<main>` element of the page: without the scripts and styles of the program.
fn main_of(questions: &[Question]) -> String {
    let html = render(questions, 90, None);
    let start = html.find("<main").expect("start of main");
    let end = html.find("</main>").expect("end of main") + "</main>".len();
    html[start..end].to_owned()
}

/// The question file with 1 question, this context and these options.
fn file(context: &str, options: &str) -> String {
    format!("---\nask: Which one?\n---\n{context}\n{options}\n")
}

/// The error text of a file that is not valid.
fn error(src: &str) -> String {
    parse(src).expect_err(src).to_string()
}

/// One tag of a page: its name and its attributes with their raw values.
struct Tag {
    name: String,
    attrs: Vec<(String, String)>,
}

/// All start tags of the markup, read as a browser does: a `>` in a quoted value ends no tag.
fn tags(html: &str) -> Vec<Tag> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        rest = &rest[start + 1..];
        if !rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .expect("end of a tag name");
        let name = rest[..end].to_ascii_lowercase();
        rest = &rest[end..];
        let mut attrs = Vec::new();
        loop {
            rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
            if let Some(after) = rest.strip_prefix('>') {
                rest = after;
                break;
            }
            let end = rest
                .find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/'))
                .expect("end of an attribute name");
            let key = rest[..end].to_ascii_lowercase();
            rest = &rest[end..];
            let mut value = String::new();
            if let Some(after) = rest.strip_prefix('=') {
                let quote = after.chars().next().expect("an attribute value");
                assert!(matches!(quote, '"' | '\''), "no quotes in {name} {key}");
                let (v, after) = after[1..].split_once(quote).expect("end of a value");
                value = v.to_owned();
                rest = after;
            }
            attrs.push((key, value));
        }
        out.push(Tag { name, attrs });
    }
    out
}

fn count(tags: &[Tag], name: &str) -> usize {
    tags.iter().filter(|t| t.name == name).count()
}

/// The values of an attribute, in page order.
fn values<'a>(tags: &'a [Tag], key: &str) -> Vec<&'a str> {
    tags.iter()
        .flat_map(|t| &t.attrs)
        .filter(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .collect()
}

fn assert_unique_ids(tags: &[Tag]) {
    let mut seen = BTreeSet::new();
    for id in values(tags, "id") {
        assert!(seen.insert(id), "the id {id} occurs twice");
    }
}

/// An empty folder for the files of one test.
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("make the test folder");
    dir
}

/// Runs `ask` on a file, outside of a terminal session.
fn ask(file: &Path, work: &Path) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpickrs"));
    for terminal in ["AGTERM", "NGTERM"] {
        for name in ["ENABLED", "SESSION_ID", "PANE_ID"] {
            command.env_remove(format!("{terminal}_{name}"));
        }
    }
    command
        .arg("ask")
        .arg(file)
        .current_dir(work)
        .output()
        .expect("run nitpickrs")
}

#[test]
fn ask_main_of_a_plain_file_is_unchanged() {
    for name in ["ask", "multi"] {
        let main = main_of(&questions(&read(&format!("fixtures/{name}.md"))));
        let golden = read(&format!("golden/{name}-main.html"));
        assert_eq!(main, golden.trim_end(), "{name}");
    }
}

#[test]
fn ask_context_shows_paragraph_table_and_code() {
    let context = "One **bold** paragraph.\n\n## Numbers\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n\
                   ```rust\nlet x = 1;\n```\n\n* a list item\n\n![only the text](x.png)\n";
    let html = main_of(&questions(&file(context, "- A\n- B")));
    let first_card = html.find("<label class=\"card\">").expect("a card");
    for part in [
        "<strong>bold</strong>",
        "Numbers",
        "<table>",
        "<td>2</td>",
        "let x = 1;",
        "a list item",
        "only the text",
    ] {
        let at = html
            .find(part)
            .unwrap_or_else(|| panic!("no {part}: {html}"));
        assert!(at < first_card, "{part} stands above the options");
    }
    let tags = tags(&html);
    assert_eq!(count(&tags, "pre"), 1);
    assert_eq!(count(&tags, "img"), 0, "an image in the context is text");
    assert_eq!(values(&tags, "data-at"), [""; 0]);
    assert_eq!(values(&tags, "tabindex"), [""; 0]);
    // The only buttons are the time and Send.
    assert_eq!(count(&tags, "button"), 2);
    assert!(!html.contains("block-marker"));
}

#[test]
fn ask_context_keeps_option_like_lines_inside_a_fence() {
    for fence in ["```", "~~~"] {
        let context = format!("{fence}yaml\n---\n- not an option\n---\n{fence}\n");
        let found = questions(&file(&context, "- Real"));
        assert_eq!(found.len(), 1, "{fence}");
        assert_eq!(found[0].options.len(), 1, "{fence}");
        assert_eq!(found[0].options[0].id, "real");
        assert_eq!(found[0].context.trim(), context.trim());
        let html = main_of(&found);
        let first_card = html.find("<label class=\"card\">").expect("a card");
        assert!(html.find("- not an option").expect("the line") < first_card);
    }
}

#[test]
fn ask_draws_diagrams_in_context_and_option() {
    let context = "```mermaid\nflowchart LR\n  A[Start] -->|go| B[End]\n```\n";
    let options = "- A\n  ```mermaid\n  flowchart LR\n    A[Start] -->|go| B[End]\n  ```\n- B";
    let one = file(context, options);
    for (src, diagrams) in [(one.clone(), 2), (format!("{one}{one}"), 4)] {
        let html = main_of(&questions(&src));
        let tags = tags(&html);
        // The icons of the time are also an SVG, so count the diagram blocks.
        assert_eq!(html.matches("diagram-block").count(), diagrams);
        assert_eq!(count(&tags, "svg"), 2 + diagrams, "{html}");
        assert_eq!(count(&tags, "pre"), 0, "no diagram is a code block");
        assert_eq!(values(&tags, "data-at"), [""; 0]);
        assert_eq!(values(&tags, "tabindex"), [""; 0]);
        assert_unique_ids(&tags);
    }
    let html = main_of(&questions(&one));
    let card = html.find("<label class=\"card\">").expect("a card");
    let place = |n: usize| {
        html.match_indices("diagram-block")
            .nth(n)
            .expect("a block")
            .0
    };
    assert!(place(0) < card && card < place(1));
}

#[test]
fn ask_diagram_that_does_not_render_is_a_code_block() {
    // A pie chart is a type that nitpickrs does not draw.
    let context = "```mermaid\npie\n  \"context part\" : 1\n```\n";
    let options = "- A\n  ```mermaid\n  pie\n    \"option part\" : 1\n  ```";
    let html = main_of(&questions(&file(context, options)));
    let tags = tags(&html);
    assert_eq!(count(&tags, "svg"), 2, "only the icons of the time: {html}");
    assert_eq!(count(&tags, "pre"), 2);
    let card = html.find("<label class=\"card\">").expect("a card");
    assert!(html.find("context part").expect("the context source") < card);
    assert!(html.find("option part").expect("the option source") > card);
}

#[test]
fn ask_text_after_an_option_is_still_an_error() {
    assert_eq!(
        error(&file("Context.\n", "- A\n  + pro\nstray text")),
        "line 8: expected an option line starting with `- `"
    );
    assert_eq!(
        error(&file("", "- A\n  stray detail")),
        "line 6: an indented line must start with `+ ` (pro), `- ` (con), `![` (picture) \
         or a `mermaid` fence (diagram)"
    );
    assert_eq!(
        error(&file("", "- A\n  ```rust\n  let x = 1;\n  ```")),
        "line 6: a code fence below an option must be a `mermaid` fence"
    );
}

#[test]
fn ask_hostile_file_gives_no_active_content() {
    let dir = folder("ask-hostile");
    fs::write(dir.join("p.png"), PNG).expect("write the picture");
    let context = "<script>alert(1)</script>\n\nText <img src=x onerror=alert(2)> \
                   [bad](javascript:alert(3)) [data](data:text/html,x) [good](https://example.com)\n\n\
                   <iframe src=\"https://example.com\"></iframe>\n\n\
                   ```mermaid\nflowchart LR\n  A[\"<script>alert(4)</script>\"] --> B\n  \
                   click A \"javascript:alert(5)\"\n```\n";
    let options = "- A <script>alert(6)</script>\n  \
                   ![\"><script>alert(7)</script><b onclick=\"alert(8)](p.png)\n  \
                   ```mermaid\n  flowchart LR\n    C[\"<img src=x onerror=alert(9)>\"] --> D\n    \
                   click C \"javascript:alert(10)\"\n    style C fill:url(https://example.com/x)\n  ```";
    let found = parse_in(&file(context, options), &dir).expect("a valid file");
    let html = main_of(&found);
    let tags = tags(&html);
    for name in [
        "script",
        "iframe",
        "object",
        "embed",
        "foreignobject",
        "b",
        "style",
        "link",
        "form",
        "base",
        "meta",
        "animate",
        "set",
    ] {
        assert_eq!(count(&tags, name), 0, "<{name}> in {html}");
    }
    for (key, value) in tags.iter().flat_map(|t| &t.attrs) {
        assert!(!key.starts_with("on"), "the event handler {key}={value}");
        assert!(key != "srcdoc" && key != "action", "{key}={value}");
        if key == "href" || key == "xlink:href" {
            assert!(
                value.starts_with('#') || value == "https://example.com",
                "the address {value}"
            );
        }
        if key == "src" {
            assert!(value.starts_with("data:image/png;base64,"), "{value}");
        }
        if key == "style" || key == "fill" {
            assert!(!value.contains("example.com"), "{key}={value}");
        }
    }
    assert_eq!(count(&tags, "a"), 1, "only the https link is a link");
    assert_eq!(count(&tags, "img"), 1, "only the picture of the option");
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(html.contains("alt=\"&quot;&gt;&lt;script&gt;alert(7)"));
}

#[test]
fn ask_embeds_png_jpeg_webp_and_gif() {
    let src = "---\nask: Which picture?\n---\n- A\n  ![first](pictures/sidebar.png)\n  \
               ![second](pictures/tabs.jpg)\n- B\n  ![third](pictures/search.webp)\n  \
               ![fourth](pictures/tabs.gif)\n";
    // `parse` starts at the working folder of the test, the root of the package.
    assert!(parse(src).is_err());
    let html = main_of(&parse_in(src, &tests().join("fixtures")).expect("a valid file"));
    let tags = tags(&html);
    let sources = values(&tags, "src");
    // The first bytes of each format in base64.
    let heads = [
        "data:image/png;base64,iVBORw0KGgo",
        "data:image/jpeg;base64,/9j/",
        "data:image/webp;base64,UklGR",
        "data:image/gif;base64,R0lGOD",
    ];
    assert_eq!(sources.len(), heads.len());
    for (source, head) in sources.iter().zip(heads) {
        assert!(source.starts_with(head), "{head}: {}", &source[..40]);
    }
    assert_eq!(values(&tags, "alt"), ["first", "second", "third", "fourth"]);

    // The program takes the folder of the file, not its working folder: without a terminal it
    // comes as far as the exit code 3.
    let out = ask(&tests().join("fixtures/ask-visuals.md"), &folder("ask-cwd"));
    assert_eq!(out.status.code(), Some(3), "{out:?}");
}

#[test]
fn ask_refuses_bad_pictures() {
    let dir = folder("ask-pictures");
    let write = |name: &str, head: &[u8], size: usize| {
        let mut data = head.to_vec();
        data.resize(size.max(head.len()), 0);
        fs::write(dir.join(name), data).expect("write a picture");
    };
    let mib = 1024 * 1024;
    write("ok.png", PNG, 0);
    write("max.png", PNG, 2 * mib);
    write("large.png", PNG, 2 * mib + 1);
    write("text.png", b"no picture", 0);
    write(
        "draw.svg",
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        0,
    );

    let max = "\n  ![x](max.png)";
    let four = format!("- A{}\n- B{max}", max.repeat(3));
    let ok = "\n  ![x](ok.png)";
    // The options start in line 4.
    let cases = [
        ("svg", "- A\n  ![x](draw.svg)".to_owned(), 5, "is not PNG"),
        (
            "wrong format",
            "- A\n\n  ![x](text.png)".to_owned(),
            6,
            "is not PNG",
        ),
        (
            "missing",
            "- A\n- B\n  ![x](gone.png)".to_owned(),
            6,
            "cannot read",
        ),
        (
            "web",
            "- A\n  ![x](https://example.com/a.png)".to_owned(),
            5,
            "must be a file",
        ),
        (
            "4th",
            format!("- A{}", ok.repeat(4)),
            8,
            "at most 3 pictures",
        ),
        (
            "2 MiB",
            "- A\n  ![x](large.png)".to_owned(),
            5,
            "larger than 2 MiB",
        ),
        ("8 MiB", format!("{four}{ok}"), 10, "larger than 8 MiB"),
    ];
    let file = dir.join("ask.md");
    for (name, options, line, message) in cases {
        fs::write(&file, format!("---\nask: Which one?\n---\n{options}\n")).expect("write");
        let out = ask(&file, &dir);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{name}: {stderr}");
        assert_eq!(out.stdout, [0; 0], "{name}");
        assert!(
            stderr.contains(&format!(": line {line}: ")),
            "{name}: {stderr}"
        );
        assert!(stderr.contains(message), "{name}: {stderr}");
    }
    // Exactly 2 MiB for a file and 8 MiB for the page are valid.
    fs::write(&file, format!("---\nask: Which one?\n---\n{four}\n")).expect("write");
    assert_eq!(ask(&file, &dir).status.code(), Some(3), "no terminal");
}

#[test]
fn ask_page_shows_each_question_with_its_own_inputs() {
    let src = "---\nask: First?\n---\nFirst context.\n\n- *Same\n- *Other\n\
               ---\nask: Second?\nmulti: true\n---\nSecond context.\n\n- *Same\n- *More\n- Rest\n";
    let html = main_of(&questions(src));
    let place = |text: &str| {
        html.find(text)
            .unwrap_or_else(|| panic!("no {text}: {html}"))
    };
    let order = [
        "First?",
        "First context.",
        "<input type=\"radio\" name=\"q1\" value=\"same\" checked>",
        "<input type=\"radio\" name=\"q1\" value=\"other\">",
        "Second?",
        "Second context.",
        "<input type=\"checkbox\" name=\"q2\" value=\"same\" checked>",
        "<input type=\"checkbox\" name=\"q2\" value=\"more\" checked>",
        "<input type=\"checkbox\" name=\"q2\" value=\"rest\">",
        "<textarea id=\"note\"",
        "<button id=\"send\"",
    ];
    assert!(order.map(place).is_sorted(), "{html}");
    let tags = tags(&html);
    assert_eq!(count(&tags, "input"), 5);
    assert_eq!(count(&tags, "textarea"), 1);
    assert_eq!(html.matches("id=\"send\"").count(), 1);
    assert_unique_ids(&tags);
}

#[test]
fn ask_refuses_a_tenth_question() {
    let one = "---\nask: Which one?\n---\n- A\n";
    assert_eq!(questions(&one.repeat(9)).len(), 9);
    // Each question has 4 lines, so the 10th starts in line 37.
    assert_eq!(
        error(&one.repeat(10)),
        "line 37: a file can have at most 9 questions"
    );
}

#[test]
fn ask_answer_has_a_key_for_each_question() {
    // The page may send the fields in another order.
    let value = r#"{"note":"see the plan","q3":["a","b"],"q1":["redis"],"q2":[]}"#;
    let submit = parse_ask(value, 3).expect("a valid answer");
    assert_eq!(
        submit.outcome.to_json().expect("JSON"),
        r#"{"status":"answered","a":{"q1":["redis"],"q2":[],"q3":["a","b"],"note":"see the plan"}}"#
    );
    for bad in [
        r#"{"q1":[],"q2":[]}"#,
        r#"{"q1":[],"q2":[],"q3":[],"q4":[]}"#,
        r#"{"q1":[],"q2":[],"q3":[],"other":1}"#,
    ] {
        assert!(parse_ask(bad, 3).is_err(), "{bad}");
    }
}

#[test]
fn ask_script_sends_and_restores_several_questions() {
    scenario::run("^ask several: ");
}

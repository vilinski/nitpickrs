//! The unit tests of the question parser.

use super::*;

/// Parses a file with 1 question.
fn parse(src: &str) -> Result<Question, ParseError> {
    super::parse(src).map(|mut all| {
        assert_eq!(all.len(), 1);
        all.remove(0)
    })
}

fn err(src: &str) -> ParseError {
    parse(src).unwrap_err()
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(ToString::to_string).collect()
}

#[test]
fn plan_example() {
    let src = "---\n\
               ask: Which store for sessions?\n\
               ---\n\
               - *Redis | already runs the job queue\n\
               \x20 + sub-ms reads\n\
               \x20 - another service\n\
               - Postgres table | no new service\n";
    let q = parse(src).unwrap();
    assert_eq!(q.ask, "Which store for sessions?");
    assert!(!q.multi);
    assert_eq!(q.options.len(), 2);
    let redis = &q.options[0];
    assert_eq!(redis.id, "redis");
    assert_eq!(redis.label, "Redis");
    assert_eq!(
        redis.subtitle.as_deref(),
        Some("already runs the job queue")
    );
    assert!(redis.recommended);
    assert_eq!(redis.pros, strings(&["sub-ms reads"]));
    assert_eq!(redis.cons, strings(&["another service"]));
    let pg = &q.options[1];
    assert_eq!(pg.id, "postgres-table");
    assert_eq!(pg.label, "Postgres table");
    assert_eq!(pg.subtitle.as_deref(), Some("no new service"));
    assert!(!pg.recommended);
    assert_eq!(pg.pros, [] as [String; 0]);
    assert_eq!(pg.cons, [] as [String; 0]);
}

#[test]
fn multi_true() {
    let q = parse("---\nask: Pick\nmulti: true\n---\n- A\n- B\n").unwrap();
    assert!(q.multi);
    assert_eq!(q.options.len(), 2);
}

#[test]
fn multi_false_is_accepted() {
    let q = parse("---\nask: Pick\nmulti: false\n---\n- A\n").unwrap();
    assert!(!q.multi);
}

#[test]
fn crlf_input() {
    let src =
        "---\r\nask: Pick\r\nmulti: true\r\n---\r\n- *A | sub\r\n  + good\r\n  - bad\r\n- B\r\n";
    let q = parse(src).unwrap();
    assert_eq!(q.ask, "Pick");
    assert!(q.multi);
    assert_eq!(q.options[0].subtitle.as_deref(), Some("sub"));
    assert_eq!(q.options[0].pros, strings(&["good"]));
    assert_eq!(q.options[0].cons, strings(&["bad"]));
    assert_eq!(q.options[1].label, "B");
}

#[test]
fn leading_bom_is_stripped() {
    let q = parse("\u{feff}---\nask: Pick\n---\n- A\n").unwrap();
    assert_eq!(q.ask, "Pick");
}

#[test]
fn frontmatter_splits_at_first_colon_and_skips_empty_lines() {
    let q = parse("---\n\n  ask :  Why: because  \n\n---\n- A\n").unwrap();
    assert_eq!(q.ask, "Why: because");
}

#[test]
fn star_with_spaces_and_several_recommended() {
    let q = parse("---\nask: Pick\n---\n- *   A\n- * B\n- C\n").unwrap();
    assert!(q.options[0].recommended);
    assert_eq!(q.options[0].label, "A");
    assert!(q.options[1].recommended);
    assert!(!q.options[2].recommended);
}

#[test]
fn empty_subtitle_is_none() {
    let q = parse("---\nask: Pick\n---\n- A |   \n- B | x | y\n").unwrap();
    assert_eq!(q.options[0].subtitle, None);
    assert_eq!(q.options[1].subtitle.as_deref(), Some("x | y"));
}

#[test]
fn blank_lines_and_tab_indent_in_body() {
    let src = "---\nask: Pick\n---\n\n- A\n\n\t+ p\n   \n\t- c\n";
    let q = parse(src).unwrap();
    assert_eq!(q.options[0].pros, strings(&["p"]));
    assert_eq!(q.options[0].cons, strings(&["c"]));
}

#[test]
fn slug_cases() {
    assert_eq!(slug("Postgres table"), "postgres-table");
    assert_eq!(slug("  C++ / Rust!"), "c-rust");
    assert_eq!(slug("Ünïcode"), "ünïcode");
    assert_eq!(slug("Ревью плана"), "ревью-плана");
    assert_eq!(slug("Ревью v2"), "ревью-v2");
    assert_eq!(slug("ΑΒΓ δ"), "αβγ-δ");
    assert_eq!(slug("a---b"), "a-b");
    assert_eq!(slug("Option 2"), "option-2");
    assert_eq!(slug("!!!"), "");
    assert_eq!(slug(""), "");
}

#[test]
fn error_no_frontmatter() {
    assert_eq!(err("- A\n").line, 1);
    assert_eq!(err("").line, 1);
    assert_eq!(err("\n---\nask: x\n---\n- A\n").line, 1);
}

#[test]
fn error_unclosed_frontmatter() {
    let e = err("---\nask: x\n- A\n");
    assert_eq!(e.line, 1);
    assert!(e.message.contains("not closed"), "{e}");
}

#[test]
fn error_missing_ask() {
    let e = err("---\nmulti: true\n---\n- A\n");
    assert_eq!(e.line, 3);
    assert!(e.message.contains("ask"), "{e}");
    let e = err("---\nask:   \n---\n- A\n");
    assert_eq!(e.line, 2);
}

#[test]
fn error_unknown_key() {
    let e = err("---\nask: x\ncolor: red\n---\n- A\n");
    assert_eq!(e.line, 3);
    assert!(e.message.contains("color"), "{e}");
}

#[test]
fn error_duplicate_key() {
    let e = err("---\nask: x\nask: y\n---\n- A\n");
    assert_eq!(e.line, 3);
    let e = err("---\nask: x\nmulti: true\nmulti: false\n---\n- A\n");
    assert_eq!(e.line, 4);
}

#[test]
fn error_frontmatter_line_without_colon() {
    let e = err("---\nask: x\nmulti\n---\n- A\n");
    assert_eq!(e.line, 3);
}

#[test]
fn error_bad_multi() {
    let e = err("---\nask: x\nmulti: yes\n---\n- A\n");
    assert_eq!(e.line, 3);
    assert!(e.message.contains("yes"), "{e}");
    assert_eq!(err("---\nask: x\nmulti: True\n---\n- A\n").line, 3);
}

#[test]
fn error_no_options() {
    let e = err("---\nask: x\n---\n\n");
    assert_eq!(e.line, 3);
    assert!(e.message.contains("option"), "{e}");
}

#[test]
fn error_stray_body_text() {
    let e = err("---\nask: x\n---\n- A\nhello\n");
    assert_eq!(e.line, 5);
    let e = err("---\nask: x\n---\n- A\n  hello\n");
    assert_eq!(e.line, 5);
    let e = err("---\nask: x\n---\n-A\n");
    assert_eq!(e.line, 3);
    assert_eq!(e.message, "at least one option is required");
}

#[test]
fn an_indented_line_before_the_first_option_is_context() {
    let q = parse("---\nask: x\n---\n  + early\n- A\n").unwrap();
    assert_eq!(q.context, "  + early\n");
    assert_eq!(q.options.len(), 1);
}

#[test]
fn error_empty_label() {
    assert_eq!(err("---\nask: x\n---\n- | sub\n").line, 4);
    assert_eq!(err("---\nask: x\n---\n- A\n- *\n").line, 5);
}

#[test]
fn error_empty_slug() {
    let e = err("---\nask: x\n---\n- !!!\n");
    assert_eq!(e.line, 4);
    assert!(e.message.contains("empty id"), "{e}");
}

#[test]
fn error_duplicate_id() {
    let e = err("---\nask: x\n---\n- Foo Bar\n- A\n- foo-bar\n");
    assert_eq!(e.line, 6);
    assert!(e.message.contains("foo-bar"), "{e}");
    assert!(e.message.contains("line 4"), "{e}");
}

#[test]
fn error_display() {
    let e = ParseError::new(3, "boom");
    assert_eq!(e.to_string(), "line 3: boom");
}

#[test]
fn a_list_in_a_fence_of_the_context_is_no_option() {
    // The closing line of the fence belongs to the list item, so the option follows it.
    let src = "---\nask: x\n---\n* ```sh\n  - no\n  ```\n\n- A\n";
    let q = parse(src).unwrap();
    assert_eq!(q.context, "* ```sh\n  - no\n  ```\n\n");
    assert_eq!(q.options[0].id, "a");
}

#[test]
fn error_open_fence() {
    let e = err("---\nask: x\n---\ntext\n\n```\n- A\n");
    assert_eq!((e.line, &*e.message), (6, "the code fence is not closed"));
    let e = err("---\nask: x\n---\n- A\n  ```mermaid\n  flowchart LR\n- B\n");
    assert_eq!((e.line, &*e.message), (5, "the code fence is not closed"));
    // A closed fence without an option is only a missing option.
    assert_eq!(err("---\nask: x\n---\n```\n- A\n```\n").line, 3);
}

#[test]
fn option_diagram_loses_its_indent() {
    let src =
        "---\nask: x\n---\n- A\n  ~~~mermaid\n  flowchart LR\n    a --> b\n---\n  ~~~\n  + pro\n";
    let q = parse(src).unwrap();
    assert_eq!(
        q.options[0].diagram.as_deref(),
        Some("flowchart LR\n  a --> b\n---\n")
    );
    assert_eq!(q.options[0].pros, ["pro"]);
}

#[test]
fn error_option_fences() {
    assert_eq!(err("---\nask: x\n---\n- A\n  ```sh\n  ```\n").line, 5);
    let two = "---\nask: x\n---\n- A\n  ```mermaid\n  a\n  ```\n  ```mermaid\n  b\n  ```\n";
    assert_eq!(err(two).line, 8);
}

#[test]
fn several_questions_have_their_own_ids_and_lines() {
    let src = "---\r\nask: x\r\n---\r\n- A\r\n\r\n---\r\nask: y\r\nmulti: true\r\n---\r\nwhy\r\n\r\n- A\r\n";
    let all = super::parse(src).unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(
        (&*all[0].ask, all[0].multi, &*all[0].context),
        ("x", false, "")
    );
    assert_eq!((&*all[1].ask, all[1].multi), ("y", true));
    assert_eq!(all[1].context.trim(), "why");
    assert_eq!(all[1].options[0].id, "a");
    let e = super::parse("---\nask: x\n---\n- A\n---\nask: y\n---\n").unwrap_err();
    assert_eq!(e.to_string(), "line 7: at least one option is required");
    let e = super::parse("---\nask: x\n---\n- A\n---\n").unwrap_err();
    assert_eq!(e.line, 5);
}

#[test]
fn error_rule_in_the_context_names_the_rule() {
    let e = err("---\nask: x\n---\nText.\n\n---\n\n- A\n");
    assert_eq!(e.line, 6);
    assert!(e.message.contains("`***`"), "{e}");
    let q = parse("---\nask: x\n---\nText.\n\n***\n\n- A\n").unwrap();
    assert_eq!(q.context, "Text.\n\n***\n\n");
}

#[test]
fn error_open_diagram_before_another_diagram() {
    let e =
        err("---\nask: x\n---\n- A\n  ```mermaid\n  a-->b\n- B\n  ```mermaid\n  c-->d\n  ```\n");
    assert_eq!(e.line, 5);
    assert_eq!(e.message, "the code fence is not closed");
}

#[test]
fn error_open_context_fence_before_an_option_diagram() {
    for info in ["mermaid", "sh"] {
        for rest in ["- B\n", ""] {
            let e = err(&format!(
                "---\nask: x\n---\n```{info}\na-->b\n\n- A\n  ```mermaid\n  c-->d\n  ```\n{rest}"
            ));
            assert_eq!(
                (e.line, &*e.message),
                (4, "the code fence is not closed"),
                "{info}, {rest:?}"
            );
        }
    }
}

#[test]
fn a_closed_context_fence_before_an_option_diagram_is_valid() {
    for context in [
        "```mermaid\na-->b\n```\n",
        "````md\n```mermaid\na-->b\n```\n````\n",
        "~~~md\n```mermaid\na-->b\n```\n~~~\n",
    ] {
        let q = parse(&format!(
            "---\nask: x\n---\n{context}\n- A\n  ```mermaid\n  c-->d\n  ```\n- B\n"
        ))
        .unwrap();
        assert_eq!(q.context.trim_end(), context.trim_end());
        let ids: Vec<&str> = q.options.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"], "{context}");
        assert_eq!(q.options[0].diagram.as_deref(), Some("c-->d\n"));
    }
}

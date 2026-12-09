//! End-to-end tests of the binary. They never open a real overlay:
//! every command runs with the terminal variables removed.

use std::process::{Command, Output};

fn nitpickrs(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpickrs"))
        .args(args)
        .env_remove("AGTERM_ENABLED")
        .env_remove("AGTERM_SESSION_ID")
        .env_remove("NGTERM_ENABLED")
        .env_remove("NGTERM_SESSION_ID")
        .output()
        .expect("run nitpickrs")
}

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn valid_file_without_terminal_exits_3() {
    let o = nitpickrs(&["ask", &fixture("ask.md")]);
    assert_eq!(o.status.code(), Some(3));
    assert!(o.stdout.is_empty());
    assert!(text(&o.stderr).contains(
        "nitpickrs: no agterm or ngterm session found (AGTERM_SESSION_ID or NGTERM_SESSION_ID)"
    ));
}

#[test]
fn cyrillic_labels_are_accepted() {
    let o = nitpickrs(&["ask", &fixture("cyrillic.md")]);
    assert_eq!(o.status.code(), Some(3), "{}", text(&o.stderr));
    assert!(o.stdout.is_empty());
    assert!(!text(&o.stderr).contains("empty id"));
}

#[test]
fn invalid_file_exits_1_with_line_message() {
    let o = nitpickrs(&["ask", &fixture("bad.md")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(o.stdout.is_empty());
    assert!(text(&o.stderr).contains("line "), "{}", text(&o.stderr));
}

#[test]
fn missing_file_exits_1() {
    let o = nitpickrs(&["ask", &fixture("does-not-exist.md")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(o.stdout.is_empty());
    assert!(text(&o.stderr).contains("cannot read"));
}

#[test]
fn ask_without_file_exits_1() {
    let o = nitpickrs(&["ask"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(o.stdout.is_empty());
    assert!(!o.stderr.is_empty());
}

#[test]
fn wait_without_terminal_exits_3() {
    let o = nitpickrs(&["wait", "abc"]);
    assert_eq!(o.status.code(), Some(3));
    assert!(o.stdout.is_empty());
    assert!(text(&o.stderr).contains("no agterm or ngterm session found"));
}

#[test]
fn help_lists_subcommands() {
    let o = nitpickrs(&["--help"]);
    assert_eq!(o.status.code(), Some(0));
    let out = text(&o.stdout);
    assert!(out.contains("ask"), "{out}");
    assert!(out.contains("wait"), "{out}");
}

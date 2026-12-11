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
    assert_eq!(o.stdout, b"");
    assert!(text(&o.stderr).contains(
        "nitpickrs: no agterm or ngterm session found (AGTERM_SESSION_ID or NGTERM_SESSION_ID)"
    ));
}

#[test]
fn cyrillic_labels_are_accepted() {
    let o = nitpickrs(&["ask", &fixture("cyrillic.md")]);
    assert_eq!(o.status.code(), Some(3), "{}", text(&o.stderr));
    assert_eq!(o.stdout, b"");
    assert!(!text(&o.stderr).contains("empty id"));
}

#[test]
fn invalid_file_exits_1_with_line_message() {
    let o = nitpickrs(&["ask", &fixture("bad.md")]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(o.stdout, b"");
    assert!(text(&o.stderr).contains("line "), "{}", text(&o.stderr));
}

#[test]
fn missing_file_exits_1() {
    let o = nitpickrs(&["ask", &fixture("does-not-exist.md")]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(o.stdout, b"");
    assert!(text(&o.stderr).contains("cannot read"));
}

#[test]
fn ask_without_file_exits_1() {
    let o = nitpickrs(&["ask"]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(o.stdout, b"");
    assert_ne!(o.stderr, b"");
}

#[test]
fn wait_command_is_a_usage_error() {
    let o = nitpickrs(&["wait", "abc"]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(o.stdout, b"");
    assert_ne!(o.stderr, b"");
}

#[test]
fn help_lists_subcommands() {
    let o = nitpickrs(&["--help"]);
    assert_eq!(o.status.code(), Some(0));
    let out = text(&o.stdout);
    assert!(out.contains("ask"), "{out}");
    assert!(out.contains("review"), "{out}");
    assert!(!out.contains("wait"), "{out}");
}

#[test]
fn review_valid_file_without_terminal_exits_3() {
    let o = nitpickrs(&["review", &fixture("review.md")]);
    assert_eq!(o.status.code(), Some(3), "{}", text(&o.stderr));
    assert_eq!(o.stdout, b"");
    assert!(text(&o.stderr).contains("no agterm or ngterm session found"));
}

#[test]
fn review_empty_file_is_valid() {
    let o = nitpickrs(&["review", &fixture("empty.md")]);
    assert_eq!(o.status.code(), Some(3), "{}", text(&o.stderr));
    assert_eq!(o.stdout, b"");
}

#[test]
fn review_with_valid_notes_file_exits_3() {
    for notes in ["notes-reviewed.json", "notes-timeout.json"] {
        let o = nitpickrs(&["review", &fixture("review.md"), "--notes", &fixture(notes)]);
        assert_eq!(o.status.code(), Some(3), "{notes}: {}", text(&o.stderr));
        assert_eq!(o.stdout, b"");
    }
}

#[test]
fn review_missing_file_exits_1() {
    let missing = fixture("does-not-exist.md");
    let o = nitpickrs(&["review", &missing]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(o.stdout, b"");
    let err = text(&o.stderr);
    assert!(
        err.contains("cannot read") && err.contains(&missing),
        "{err}"
    );
}

#[test]
fn review_bad_notes_files_exit_1_and_name_the_file() {
    for notes in [
        "does-not-exist.json",
        "notes-invalid.json",
        "notes-dismissed.json",
    ] {
        let path = fixture(notes);
        let o = nitpickrs(&["review", &fixture("review.md"), "--notes", &path]);
        assert_eq!(o.status.code(), Some(1), "{notes}");
        assert_eq!(o.stdout, b"");
        let err = text(&o.stderr);
        assert!(err.contains(&path), "{notes}: {err}");
    }
}

/// The help text of a subcommand with all whitespace runs as one space (clap wraps long lines).
fn help(cmd: &str) -> String {
    let o = nitpickrs(&[cmd, "--help"]);
    assert_eq!(o.status.code(), Some(0));
    text(&o.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn review_help_shows_timeout_600_and_idle_240() {
    let out = help("review");
    assert!(out.contains("--timeout <TIMEOUT>"), "{out}");
    assert!(out.contains("[default: 600]"), "{out}");
    assert!(out.contains("--idle <IDLE>"), "{out}");
    assert!(out.contains("[default: 240]"), "{out}");
}

#[test]
fn ask_help_keeps_timeout_90_and_has_no_idle() {
    let out = help("ask");
    assert!(out.contains("[default: 90]"), "{out}");
    assert!(!out.contains("--idle"), "{out}");
}

#[test]
fn review_idle_zero_is_a_usage_error() {
    let o = nitpickrs(&["review", &fixture("review.md"), "--idle", "0"]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(o.stdout, b"");
    assert_ne!(o.stderr, b"");
}

#[test]
fn review_without_file_exits_1() {
    let o = nitpickrs(&["review"]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(o.stdout, b"");
    assert_ne!(o.stderr, b"");
}

//! Runs the page script in a fake page and checks how it sizes the panel and how the theme
//! menu of the ask page works.
//!
//! The cases are in `fit_harness.js`. They need Node.js in PATH:
//! the test fails without it.

mod common;

use std::path::PathBuf;
use std::process::Command;

#[test]
fn page_script_sizes_the_panel_by_the_zoom() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out = Command::new("node")
        .arg(root.join("tests/fit_harness.js"))
        .arg(root.join("assets/bridge.js"))
        .arg(root.join("assets/page.js"))
        .output()
        .unwrap_or_else(|e| {
            panic!(
                "Node.js not found: cannot start `node` ({e}); \
                 the panel fit checks need it in PATH"
            )
        });
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn panel_fit_test_fails_without_node() {
    common::assert_fails_without_node("page_script_sizes_the_panel_by_the_zoom");
}

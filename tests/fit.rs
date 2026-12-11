//! Runs the page script in a fake page and checks how it sizes the panel.
//!
//! The cases are in `fit_harness.js`. They need Node.js: without it the test is skipped.

use std::path::PathBuf;
use std::process::Command;

#[test]
fn page_script_sizes_the_panel_by_the_zoom() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out = match Command::new("node")
        .arg(root.join("tests/fit_harness.js"))
        .arg(root.join("assets/bridge.js"))
        .arg(root.join("assets/page.js"))
        .output()
    {
        Ok(out) => out,
        Err(e) => {
            eprintln!("skipped: node is not available ({e})");
            return;
        }
    };
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

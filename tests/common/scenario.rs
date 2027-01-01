//! Run selected scenarios with the same fake host and clock as the full suite.
pub(super) fn run(pattern: &str) {
    let output = std::process::Command::new("node")
        .args(["tests/page_harness.js", "assets", pattern])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

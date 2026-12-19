//! Run selected scenarios with the same fake host and clock as the full suite.
pub(super) fn run(pattern: &str) {
    let output = std::process::Command::new("node")
        .args([
            "tests/review_harness.js",
            "assets/bridge.js",
            "assets/review.js",
            "assets/page.js",
            pattern,
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

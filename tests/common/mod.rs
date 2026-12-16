//! Helpers shared by the tests that need Node.js.

use std::path::PathBuf;
use std::process::Command;

/// Runs one Node.js test in a child process without `node` in PATH.
///
/// The child is this test binary, started with `--exact <test>`. Its PATH is a new, empty
/// folder (an empty PATH entry can mean the current folder). The test must fail and say
/// that Node.js is missing.
pub fn assert_fails_without_node(test: &str) {
    let empty: PathBuf = [env!("CARGO_TARGET_TMPDIR"), "empty-path", test]
        .iter()
        .collect();
    std::fs::create_dir_all(&empty).unwrap_or_else(|e| panic!("cannot make {empty:?}: {e}"));
    let exe = std::env::current_exe().unwrap_or_else(|e| panic!("no test binary: {e}"));
    let out = Command::new(exe)
        .args(["--exact", test])
        .env("PATH", &empty)
        .output()
        .unwrap_or_else(|e| panic!("cannot start the test binary: {e}"));
    let output = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !out.status.success(),
        "`{test}` must fail without node, but it passed:\n{output}"
    );
    assert!(
        output.contains("Node.js not found: cannot start `node`")
            && output.contains("need it in PATH"),
        "`{test}` failed, but not with the Node.js message:\n{output}"
    );
}

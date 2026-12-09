//! Keeps every Rust source file small enough to read in one go.
//!
//! Clippy has no lint for the length of a file: `too_many_lines` counts the lines of one function.
//! This test is the limit for files, and it runs with `cargo test`.

use std::fs;
use std::path::{Path, PathBuf};

/// The most lines that one `.rs` file may have.
const MAX_LINES: usize = 500;

/// The directories with the Rust sources of the crate.
const ROOTS: [&str; 2] = ["src", "tests"];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("read a directory entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_rust_file_is_longer_than_the_limit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in ROOTS {
        rust_files(&root.join(dir), &mut files);
    }
    files.sort();
    assert!(files.len() > 5, "found only {} files", files.len());

    let too_long: Vec<String> = files
        .iter()
        .filter_map(|path| {
            let text = fs::read_to_string(path).expect("read a source file");
            let lines = text.lines().count();
            let name = path.strip_prefix(root).unwrap_or(path).display();
            (lines > MAX_LINES).then(|| format!("{name}: {lines} lines, the limit is {MAX_LINES}"))
        })
        .collect();
    assert_eq!(too_long, [] as [String; 0]);
}

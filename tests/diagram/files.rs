//! Verify that the renderer writes no files.
use super::*;
/// The child process of the no-file test: renders all diagram fixtures.
#[test]
fn child_renders_without_files() {
    if std::env::var_os(CHILD_VAR).is_none() {
        return;
    }
    let mut sources = vec![
        FIXTURE.to_owned(),
        TIMELINE.to_owned(),
        GANTT.to_owned(),
        include_str!("../fixtures/diagram_hostile.md").to_owned(),
    ];
    for kind in ["flowchart", "sequence", "state"] {
        for file in [format!("{kind}.mmd"), format!("{kind}.edited.mmd")] {
            sources.push(format!("# {file}\n\n```mermaid\n{}```\n", spike(&file)));
        }
    }
    for source in sources {
        let doc = render(&source);
        assert!(doc.html.contains("<svg width="));
    }
    println!("{CHILD_DONE}");
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("a readable folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            files(&path, out);
        }
        out.push(path);
    }
}

#[test]
fn a_render_writes_no_file() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("diagram-no-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dirs = [root.join("home"), root.join("cache"), root.join("cwd")];
    for dir in &dirs {
        std::fs::create_dir_all(dir).expect("a temporary folder");
    }
    let out = Command::new(std::env::current_exe().expect("the test binary"))
        .args([
            "--exact",
            "files::child_renders_without_files",
            "--nocapture",
        ])
        .env("HOME", &dirs[0])
        .env("XDG_CACHE_HOME", &dirs[1])
        .env(CHILD_VAR, "1")
        .current_dir(&dirs[2])
        .output()
        .expect("the child starts");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && stdout.contains(CHILD_DONE),
        "the child failed:\n{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut found = Vec::new();
    for dir in &dirs {
        files(dir, &mut found);
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(found.is_empty(), "the render wrote {found:?}");
}

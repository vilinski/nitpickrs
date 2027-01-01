//! The calls of `agtermctl` for the test itself, and the end of the review servers.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Finds a program in `PATH`.
pub fn which(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

/// Runs the real `agtermctl` with `--json` and returns the `result` of its reply.
pub fn ctl(real: &Path, args: &[&str]) -> Result<Value, String> {
    let out = Command::new(real)
        .args(args)
        .arg("--json")
        .output()
        .map_err(|e| format!("cannot run agtermctl: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let reply: Value = serde_json::from_str(text.trim()).map_err(|e| {
        format!(
            "agtermctl {args:?}: no JSON reply ({e}): {text} {}",
            String::from_utf8_lossy(&out.stderr)
        )
    })?;
    if reply["ok"] == Value::Bool(true) {
        Ok(reply["result"].clone())
    } else {
        Err(format!("agtermctl {args:?} failed: {reply}"))
    }
}

/// The object with this id and a `realized` field, at any depth.
pub fn find_session(node: &Value, id: &str) -> Option<Value> {
    match node {
        Value::Object(map) => {
            if map.get("id").and_then(Value::as_str) == Some(id) && map.contains_key("realized") {
                return Some(node.clone());
            }
            map.values().find_map(|v| find_session(v, id))
        }
        Value::Array(items) => items.iter().find_map(|v| find_session(v, id)),
        _ => None,
    }
}

/// Stops the review servers of a session, which keep the end of a review for the next call.
pub fn stop_servers(session: &str) {
    let dir = Path::new(&std::env::var_os("HOME").unwrap_or_default()).join(".cache/nitpickrs");
    for file in fs::read_dir(dir).into_iter().flatten().flatten() {
        let text = fs::read_to_string(file.path()).unwrap_or_default();
        let entry: Value = serde_json::from_str(&text).unwrap_or_default();
        if entry["session"] == session {
            let _ = Command::new("kill").arg(entry["pid"].to_string()).status();
            let _ = fs::remove_file(file.path());
        }
    }
}

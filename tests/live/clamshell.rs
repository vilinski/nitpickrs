//! Check the lid before a live test can wake the display.

use std::{fs, os::unix::fs::PermissionsExt, process::Command};

/// Whether the Mac can keep the display awake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lid {
    Closed,
    Open,
    Unknown,
}

/// A closed lid permits tests when it does not put the Mac to sleep.
fn parse_lid(text: &str) -> Lid {
    let value = |key: &str| {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .find(|(name, _)| name.trim() == key)
            .map(|(_, v)| v.trim())
    };
    match value("\"AppleClamshellState\"") {
        Some("Yes") if value("\"AppleClamshellCausesSleep\"") != Some("No") => Lid::Closed,
        Some("Yes" | "No") => Lid::Open,
        _ => Lid::Unknown,
    }
}

/// Continue on systems without a lid sensor.
pub(super) fn read_lid() -> Lid {
    Command::new("ioreg")
        .args(["-r", "-k", "AppleClamshellState", "-d", "1"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map_or(Lid::Unknown, |o| {
            parse_lid(&String::from_utf8_lossy(&o.stdout))
        })
}

/// Stop before any call to agterm when the lid causes sleep.
pub(super) fn stop_when_closed(lid: Lid) {
    assert!(
        lid != Lid::Closed,
        "the lid of the Mac is closed: the live tests cannot run"
    );
}

const CLOSED: &str = "\"AppleClamshellState\" = Yes\n\"AppleClamshellCausesSleep\" = Yes";

#[test]
fn clamshell_reads_closed_open_and_unknown() {
    assert_eq!(parse_lid(CLOSED), Lid::Closed);
    assert_eq!(
        parse_lid(&CLOSED.replace("Sleep\" = Yes", "Sleep\" = No")),
        Lid::Open
    );
    assert_eq!(parse_lid("\"AppleClamshellState\" = No"), Lid::Open);
    for text in ["", "\"AppleClamshellCausesSleep\" = No"] {
        assert_eq!(parse_lid(text), Lid::Unknown);
    }
    stop_when_closed(Lid::Unknown);
    stop_when_closed(Lid::Open);
}

#[test]
#[should_panic(expected = "the lid of the Mac is closed: the live tests cannot run")]
fn clamshell_closed_lid_stops_with_the_guard_text() {
    stop_when_closed(Lid::Closed);
}

#[test]
fn clamshell_closed_lid_stops_a_live_test_before_agterm() {
    let dir = std::env::temp_dir().join(format!("np-lid-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    for (name, body) in [
        ("ioreg", format!("echo '{CLOSED}'")),
        ("agtermctl", ": > agterm.called".into()),
        ("caffeinate", ": > caffeine.called".into()),
    ] {
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "ask_times_out_and_closes_the_page"])
        .current_dir(&dir)
        .env("PATH", &dir)
        .output()
        .unwrap();
    let called = dir.join("agterm.called").exists() || dir.join("caffeine.called").exists();
    fs::remove_dir_all(dir).unwrap();
    let log = String::from_utf8_lossy(&child.stdout);
    assert!(!called, "started a helper: {log}");
    assert!(
        !child.status.success()
            && log.contains("the lid of the Mac is closed: the live tests cannot run"),
        "{log}"
    );
}

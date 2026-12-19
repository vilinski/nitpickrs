//! Exercise the real page clock and the terminal dialog.
use super::{
    FIXTURE,
    harness::Live,
    review::{SHORT, output},
};
use std::time::{Duration, Instant};

fn pause(command: &str, fixture: &str) {
    let mut live = Live::new();
    let session = live.new_session();
    let start = Instant::now();
    let run = live.spawn(
        command,
        &session,
        fixture,
        Some("pause"),
        &["--timeout", "4"],
    );
    live.wait_loaded(&session);
    let a = live.wait(run, Duration::from_secs(20));
    output(&a, 4, "timeout");
    assert!(start.elapsed() > Duration::from_secs(5));
    assert!(!live.has_overlay(&session));
}

#[test]
#[ignore = "needs a running agterm"]
fn ask_pauses_and_continues_on_a_click_on_the_time() {
    pause("ask", FIXTURE);
}

#[test]
#[ignore = "needs a running agterm"]
fn review_pauses_and_continues_on_a_click_on_the_time() {
    pause("review", SHORT);
}

#[test]
#[ignore = "needs a running agterm"]
fn time_up_with_text_asks_again_in_the_terminal() {
    let mut live = Live::new();
    let session = live.new_session();
    let run = live.spawn("ask", &session, FIXTURE, Some("again"), &["--timeout", "4"]);
    let dialog = live.wait_dialog(&session, Duration::from_secs(20));
    live.cancel_dialog(&dialog);
    let a = live.wait(run, Duration::from_secs(10));
    assert_eq!(a.code, Some(4));
    assert_eq!(a.stdout, r#"{"status":"timeout"}"#);
}

#[test]
#[ignore = "needs a running agterm"]
fn the_pictures_of_pause_and_restart_in_both_themes() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut live = Live::new();
    let session = live.new_session();
    std::fs::create_dir_all("docs/design/timer").unwrap();
    for theme in ["light", "dark"] {
        for state in ["pause", "restart"] {
            let mode = format!("picture:{state}:{theme}");
            let a = live.run("ask", &session, FIXTURE, Some(&mode), &["--timeout", "122"]);
            let out = output(&a, 0, "answered");
            let data = out["a"]["note"].as_str().unwrap();
            let png = data
                .strip_prefix("data:image/png;base64,")
                .unwrap_or_else(|| panic!("capture failed: {data}"));
            let file = format!("docs/design/timer/{state}-{theme}.png");
            let mut decode = Command::new("base64")
                .arg("-D")
                .stdin(Stdio::piped())
                .stdout(std::fs::File::create(&file).unwrap())
                .spawn()
                .unwrap();
            decode
                .stdin
                .take()
                .unwrap()
                .write_all(png.as_bytes())
                .unwrap();
            let result = decode.wait_with_output().unwrap();
            assert!(
                result.status.success() && std::fs::read(file).unwrap().starts_with(b"\x89PNG")
            );
        }
    }
}

#[test]
#[ignore = "needs a running agterm"]
fn zero_timeout_returns_immediately() {
    for (command, file) in [("ask", FIXTURE), ("review", SHORT)] {
        let mut live = Live::new();
        let session = live.new_session();
        let run = live.spawn(command, &session, file, None, &["--timeout", "0"]);
        let a = live.wait(run, Duration::from_secs(5));
        assert_eq!(a.code, Some(4));
        assert_eq!(a.stdout, r#"{"status":"timeout"}"#);
    }
}

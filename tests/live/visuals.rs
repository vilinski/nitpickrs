//! Live test of an `ask` page with a context, diagrams, pictures and 2 questions.
//!
//! The page is higher than the panel can be, so the scenario scrolls to Send before it measures.

use serde_json::json;

use super::harness::Live;
use super::{
    assert_no_session_left, assert_panel_width, assert_send_visible, number, parse_report,
};

#[test]
#[ignore = "needs a running agterm"]
fn ask_with_visuals_and_two_questions_answers() {
    let mut live = Live::new();
    let session = live.new_session();
    let a = live.run(
        "ask",
        &session,
        "ask-visuals.md",
        Some("visuals"),
        &["--timeout", "30"],
    );
    assert_eq!(
        a.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        a.stdout,
        a.stderr
    );
    let (report, answer) = parse_report(&a);
    eprintln!("live: {report}");
    assert_eq!(answer["q1"], json!(["tabs"]));
    assert_eq!(
        answer["q2"],
        json!(["at-once", "after-apply", "undo-for-10-seconds"])
    );
    // The 3 pictures of the fixture are 480 pixels wide. A picture that did not load has 0.
    assert_eq!(report["images"], json!([480, 480, 480]));
    let diagrams = report["diagrams"].as_array().expect("the diagrams");
    assert_eq!(diagrams.len(), 3);
    for size in diagrams {
        assert!(size[0].as_f64() > Some(100.0), "too narrow: {report}");
        assert!(size[1].as_f64() > Some(20.0), "too low: {report}");
    }
    assert_eq!(report["sendText"], "Send (2 of 2 answered)");
    assert!(number(&report, "overlayHeight") > 0.0);
    assert_send_visible(&report);
    assert_panel_width(&report);
    assert!(
        !live.has_overlay(&session),
        "the overlay is still open after the answer"
    );
    assert_no_session_left(&mut live);
}

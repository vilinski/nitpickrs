//! Review and clean the same Markdown plan.

use nitpickrs::markdown::discussion::{Error, clean, review};
use nitpickrs::review::render;
use std::fs;
use std::process::Command;

const PLAN: &str = include_str!("fixtures/discussion.md");
const CLEAN: &str =
    "## Storage\n\nKeep logs for 3 days.\n\nKeep backups for 30 days.\n\nKeep the audit log.\n";

/// The plan after the agent did the last request and resolved the discussion.
fn resolved() -> String {
    PLAN.replace(":open", ":resolved")
        .replace("to 60 GB.\n", "to 60 GB.\n> 🤖 Agent · Done.\n")
}

#[test]
fn the_discussions_have_addresses_and_preview_matches_cleanup() {
    let plan = review(PLAN).unwrap();
    let doc = &plan.document;
    let at: Vec<&str> = doc.blocks.iter().map(|b| b.at.as_str()).collect();
    assert_eq!(
        at,
        [
            "h2:Storage",
            "h2:Storage/p1",
            "h2:Storage/d1",
            "h2:Storage/p2",
            "h2:Storage/d2",
            "h2:Storage/p3"
        ]
    );
    assert_eq!(
        doc.blocks[2].text,
        "💬 You · Keep logs for 3 days. 🤖 Agent · I changed the retention period."
    );
    assert_eq!(doc.blocks[1].text, "Keep logs for 7 days 3 days.");
    assert!(
        doc.html
            .contains("<del>7 days</del> 3 days.</p><details data-at=\"h2:Storage/d1\" data-q=\"💬 You · Keep logs for 3 days. 🤖 Agent · I changed the retention period.\"><summary>🟢 Resolved")
    );
    assert!(
        doc.html
            .contains("<details open data-at=\"h2:Storage/d2\" data-q=\"")
    );
    assert_eq!(
        doc.html
            .matches("<button class=\"reply\" type=\"button\">Reply</button></details>")
            .count(),
        2
    );
    assert!(!doc.html.contains("nitpickrs:"));
    let html = render("Plan", &plan, 60, 30, None);
    let preview = html
        .split_once("<div id=\"clean\">")
        .unwrap()
        .1
        .split_once("<div id=\"card\"")
        .unwrap()
        .0;
    assert!(preview.contains("<p>Keep logs for 3 days.</p>"));
    assert!(!preview.contains("7 days"));
    assert!(!preview.contains("details") && !preview.contains("Reply"));
    assert!(!preview.contains("data-at="));
    assert!(matches!(clean(PLAN), Err(Error::Open(13))));
    let resolved = resolved();
    assert_eq!(clean(&resolved).unwrap(), CLEAN);
    assert_eq!(clean(CLEAN).unwrap(), CLEAN);
    assert_eq!(
        clean(&resolved.replace('\n', "\r\n")).unwrap(),
        CLEAN.replace('\n', "\r\n")
    );
}

#[test]
fn keeps_author_text_and_examples_verbatim() {
    let src = concat!(
        "---\nname: test\n<!-- nitpickrs:open -->\n---\n\n",
        "> 💬 You · A real quotation\n\n~~Author text~~ and `~~x~~<!-- nitpickrs:delete -->`.\n\n",
        "~~~md\n<!-- nitpickrs:open -->\n> 💬 example\n<!-- /nitpickrs -->\n~~~\n\n",
        "    <!-- nitpickrs:resolved -->\n\n<!-- an ordinary comment -->\n\n",
        "Trailing spaces  \nNo final newline"
    );
    assert_eq!(clean(src).unwrap(), src);
    let plan = review(src).unwrap();
    assert_eq!(plan.document, nitpickrs::markdown::render(src));
    assert!(!render("Plan", &plan, 60, 30, None).contains("id=\"preview\""));
}

#[test]
fn cleanup_needs_the_last_word_of_the_agent() {
    let thread = |messages: &str| {
        format!("Text\n\n<!-- nitpickrs:resolved -->\n{messages}<!-- /nitpickrs -->\n")
    };
    for messages in [
        "> 💬 You · Why?\n",
        "> 💬 You · Why?\n> 🤖 Agent · So.\n> 💬 You · And then?\n>\n",
    ] {
        let src = thread(messages);
        assert!(matches!(clean(&src), Err(Error::Unanswered(3))), "{src}");
        // The person can still see the discussion and reply to it.
        assert!(review(&src).is_ok(), "{src}");
    }
    let src = thread("> 💬 You · Why?\n>\n> 🤖 Agent · So.\n>\n");
    assert_eq!(clean(&src).unwrap(), "Text\n\n");
}

#[test]
fn the_error_names_the_line_of_the_mark_after_a_byte_order_mark() {
    let src = "\u{feff}Text\n\n<!-- nitpickrs:open -->\n> 💬 why?\n<!-- /nitpickrs -->\n";
    assert!(matches!(clean(src), Err(Error::Open(3))));
    let src = src.replace(":open", ":resolved");
    assert!(matches!(clean(&src), Err(Error::Unanswered(3))));
    // The offset without the byte order mark is inside the emoji of the full text.
    let src = "\u{feff}💬\n<!-- nitpickrs:open -->\n> 💬 why?\n<!-- /nitpickrs -->\n";
    assert!(matches!(clean(src), Err(Error::Open(2))));
}

#[test]
fn a_carriage_return_inside_a_message_is_invalid() {
    let src = "<!-- nitpickrs:resolved -->\n> 🤖 So.\r> 💬 And then?\n<!-- /nitpickrs -->\n";
    assert!(matches!(clean(src), Err(Error::Invalid(1))));
}

#[test]
fn only_removes_marked_spans() {
    let src = "~~вчера~~<!-- nitpickrs:delete --> сегодня, ~~**old**~~<!-- nitpickrs:delete --> new.\n\n- ~~A~~<!-- nitpickrs:delete --> B\n\n~~keep~~";
    assert_eq!(clean(src).unwrap(), "сегодня, new.\n\n- B\n\n~~keep~~");
}

#[test]
fn invalid_marks_never_remove_plan_content() {
    for s in [
        "<!-- /nitpickrs -->",
        "<!-- nitpickrs:typo -->",
        "<!-- nitpickrs:resolved -->\n> 💬 missing end",
        "<!-- nitpickrs:resolved -->\n> 💬 question\nA paragraph.\n<!-- /nitpickrs -->",
        "<!-- nitpickrs:resolved -->\n> author quote\n<!-- /nitpickrs -->",
        "<!-- nitpickrs:resolved -->\n<!-- nitpickrs:open -->\n<!-- /nitpickrs -->",
        "Text<!-- nitpickrs:delete -->",
        "~~removed~~ more<!-- nitpickrs:delete -->",
        "~~two\nlines~~<!-- nitpickrs:delete -->",
    ] {
        assert!(matches!(clean(s), Err(Error::Invalid(_))), "{s}");
        assert!(review(s).is_err(), "{s}");
    }
}

#[test]
fn clean_replaces_the_file_only_when_ready() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plan.md");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_nitpickrs"))
            .arg("clean")
            .arg(&path)
            .output()
            .unwrap()
    };
    for src in [PLAN, "<!-- nitpickrs:resolved -->\n> 💬 no end"] {
        fs::write(&path, src).unwrap();
        let failure = run();
        assert_eq!(failure.status.code(), Some(1));
        assert_eq!(failure.stdout, b"");
        assert!(String::from_utf8_lossy(&failure.stderr).contains("line "));
        assert_eq!(fs::read_to_string(&path).unwrap(), src);
    }
    fs::write(&path, resolved()).unwrap();
    let permissions = fs::metadata(&path).unwrap().permissions();
    for _ in 0..2 {
        let ok = run();
        assert!(ok.status.success(), "{ok:?}");
        assert_eq!(ok.stdout, b"{\"status\":\"cleaned\"}\n");
        assert_eq!(ok.stderr, b"");
        assert_eq!(fs::read_to_string(&path).unwrap(), CLEAN);
        assert_eq!(fs::metadata(&path).unwrap().permissions(), permissions);
    }
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
}

#[test]
fn nested_deletions_cannot_remove_the_same_bytes_twice() {
    let source = "~~a ~~b~~<!-- nitpickrs:delete --> end~~<!-- nitpickrs:delete -->";
    assert!(matches!(clean(source), Err(Error::Invalid(1))));
    assert!(review(source).is_err());
}

#[test]
fn a_discussion_between_paragraphs_keeps_their_separator() {
    let source = "One\n<!-- nitpickrs:resolved -->\n> 🤖 note\n<!-- /nitpickrs -->\n\nTwo";
    assert_eq!(clean(source).unwrap(), "One\n\nTwo");
}

#[test]
fn remove_the_separator_in_a_link_or_parentheses() {
    let source = "[~~old~~<!-- nitpickrs:delete --> new](https://example.org) (~~7~~<!-- nitpickrs:delete --> 3)";
    assert_eq!(clean(source).unwrap(), "[new](https://example.org) (3)");
}

#[test]
fn keep_the_byte_order_mark_before_a_discussion() {
    let source = "\u{feff}<!-- nitpickrs:resolved -->\n> 🤖 done\n<!-- /nitpickrs -->\n\nText";
    assert_eq!(clean(source).unwrap(), "\u{feff}Text");
    assert!(
        review(source)
            .unwrap()
            .document
            .html
            .contains("<details data-at=\"d1\"")
    );
}

#[cfg(unix)]
#[test]
fn clean_refuses_a_symbolic_link() {
    let dir = tempfile::tempdir().unwrap();
    let plan = dir.path().join("plan.md");
    let link = dir.path().join("link.md");
    let src = resolved();
    fs::write(&plan, &src).unwrap();
    std::os::unix::fs::symlink(&plan, &link).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_nitpickrs"))
        .arg("clean")
        .arg(&link)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(link.is_symlink());
    assert_eq!(fs::read_to_string(plan).unwrap(), src);
}

#[test]
fn a_hidden_marker_cannot_bypass_cleanup() {
    for s in [
        "</details>\n<!-- nitpickrs:open -->\n> 💬 why?\n<!-- /nitpickrs -->\n",
        "Intro\n\n---\n<!-- nitpickrs:open -->\n> 💬 why?\n<!-- /nitpickrs -->\n---\n",
        "<div>\n~~old~~<!-- nitpickrs:delete --> new\n</div>",
    ] {
        assert!(clean(s).is_err(), "{s}");
        assert!(review(s).is_err(), "{s}");
    }
}

#[test]
fn remove_a_whole_obsolete_list_item_without_an_empty_bullet() {
    let source = "Steps:\n- ~~Old~~<!-- nitpickrs:delete -->\n- Next\n\n1. ~~Gone~~<!-- nitpickrs:delete -->\n2. Last";
    assert_eq!(clean(source).unwrap(), "Steps:\n- Next\n\n2. Last");
}

#[test]
fn keep_two_paragraphs_even_without_blank_lines_around_the_thread() {
    let source = "One\r\n<!-- nitpickrs:resolved -->\r\n> 🤖 note\r\n<!-- /nitpickrs -->\r\nTwo";
    assert_eq!(clean(source).unwrap(), "One\r\n\r\nTwo");
}

#[test]
fn a_deleted_line_does_not_split_a_paragraph_or_leave_a_heading() {
    let source =
        "a\n~~old~~<!-- nitpickrs:delete -->\nb\n\n## ~~Title~~<!-- nitpickrs:delete -->\nText";
    assert_eq!(clean(source).unwrap(), "a\nb\n\nText");
}

#[test]
fn preserve_bold_text_and_the_space_after_it() {
    let source =
        "**~~7 days~~<!-- nitpickrs:delete --> 3 days**~~x~~<!-- nitpickrs:delete --> later";
    assert_eq!(clean(source).unwrap(), "**3 days** later");
}

#[test]
fn keep_text_next_to_a_marked_deletion() {
    for (source, expected) in [
        ("~~x~~<!-- nitpickrs:delete -->\rKEEP\n", "\rKEEP\n"),
        ("1.~~x~~<!-- nitpickrs:delete -->\nKEEP", "1.\nKEEP"),
        ("#~~x~~<!-- nitpickrs:delete -->", "#"),
    ] {
        assert_eq!(clean(source).unwrap(), expected);
    }
}

#[test]
fn an_unterminated_deletion_marker_is_an_error() {
    let source = "a ~~old~~<!-- nitpickrs:delete";
    assert!(matches!(clean(source), Err(Error::Invalid(1))));
    assert!(review(source).is_err());
}

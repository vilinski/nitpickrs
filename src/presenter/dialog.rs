//! The dialog after the end of the time: open the page again with the started text?

use serde::Deserialize;

use super::{Runner, TerminalPresenter};

/// The time in seconds that the dialog waits for a button. After it, the answer is No.
pub const ASK_AGAIN_SECS: u64 = 30;
const TITLE: &str = "The time is up";
const MESSAGE: &str = "You started a text. Open the page again with your text and the full time?";
const YES: &str = "yes";

/// The output of a blocking `ask open`: `{"result":"answered","id":"yes"}`,
/// `{"result":"escaped"}` or `{"result":"cancelled"}`.
#[derive(Deserialize)]
struct DialogResult {
    result: Option<String>,
    id: Option<String>,
}

impl<R: Runner> TerminalPresenter<R> {
    /// The arguments of `ask open` for the session and, when set, the pane.
    pub(super) fn ask_again_args(&self) -> Vec<String> {
        let mut args: Vec<String> = [
            "ask",
            "open",
            TITLE,
            "--message",
            MESSAGE,
            "--button",
            "yes=Yes",
            "--button",
            "no=No",
            "--default",
            YES,
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        args.push("--timeout".into());
        args.push(ASK_AGAIN_SECS.to_string());
        args.push("--target".into());
        args.push(self.session.clone());
        if let Some(pane) = &self.pane {
            args.push("--pane-id".into());
            args.push(pane.clone());
        }
        args
    }

    /// Shows the dialog and waits for it. True only when the human clicked Yes.
    ///
    /// Every error, Escape, No and the end of the 30 seconds give false.
    /// The output of the dialog never goes to stdout of this program.
    pub(super) fn run_ask_again(&self) -> bool {
        let out = match self.run(&self.ask_again_args()) {
            Ok(out) => out,
            Err(error) => {
                eprintln!("nitpickrs: cannot ask to reopen the page: {error}");
                return false;
            }
        };
        match serde_json::from_str::<DialogResult>(out.stdout.trim()) {
            Ok(r) if out.success && r.result.as_deref() == Some("answered") => {
                r.id.as_deref() == Some(YES)
            }
            Ok(r)
                if matches!(
                    r.result.as_deref(),
                    Some("escaped" | "cancelled" | "timeout")
                ) =>
            {
                false
            }
            _ => {
                eprintln!("nitpickrs: cannot read the reply to the recovery dialog");
                false
            }
        }
    }
}

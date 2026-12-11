//! The reply of `tree --json` and the questions that the presenter asks it.

use serde::Deserialize;

use super::{Reply, Runner, TerminalPresenter};

#[derive(Deserialize)]
struct TreeResult {
    tree: TreeRoot,
}

#[derive(Deserialize)]
pub(super) struct TreeRoot {
    #[serde(default)]
    workspaces: Vec<TreeWorkspace>,
}

#[derive(Deserialize)]
struct TreeWorkspace {
    #[serde(default)]
    sessions: Vec<TreeSession>,
}

#[derive(Deserialize)]
struct TreeSession {
    id: String,
    /// Missing when the session is idle.
    #[serde(default)]
    status: Option<String>,
    #[serde(default, rename = "htmlOverlays")]
    html_overlays: Vec<TreeOverlay>,
}

#[derive(Deserialize)]
struct TreeOverlay {
    id: String,
}

/// The status of a session that is not in the tree, or of an unreadable tree.
const STATUS_UNKNOWN: &str = "active";
/// The status of a session in the tree without a `status` field.
const STATUS_IDLE: &str = "idle";

impl TreeRoot {
    fn find(&self, session: &str) -> Option<&TreeSession> {
        self.workspaces
            .iter()
            .flat_map(|w| &w.sessions)
            .find(|s| s.id == session)
    }

    /// True unless the tree shows that the slot of `session` holds an overlay other than `page`.
    /// `tree --json` lists only the frontmost window. A session that is not in the list may live
    /// in another window, so the tree cannot prove that a foreign overlay is open there.
    pub(super) fn may_close(&self, session: &str, page: &str) -> bool {
        self.find(session)
            .is_none_or(|s| s.html_overlays.iter().any(|o| o.id == page))
    }

    /// The status to set when the page is done: the status of `session` in the tree,
    /// `idle` when the field is missing, and `active` when the session is not listed.
    pub(super) fn status_to_restore(&self, session: &str) -> String {
        self.find(session).map_or_else(
            || STATUS_UNKNOWN.to_string(),
            |s| s.status.clone().unwrap_or_else(|| STATUS_IDLE.to_string()),
        )
    }
}

impl<R: Runner> TerminalPresenter<R> {
    /// Runs `tree --json` and parses the reply. `None` when it cannot be run or read.
    pub(super) fn read_tree(&self) -> Option<TreeRoot> {
        let args = vec!["tree".to_string(), "--json".into()];
        let out = self.run(&args).ok()?;
        serde_json::from_str::<Reply<TreeResult>>(out.stdout.trim())
            .ok()
            .and_then(|r| r.result)
            .map(|r| r.tree)
    }

    /// The status to set when the page is done. `active` when the tree cannot be read.
    pub(super) fn status_to_restore(&self) -> String {
        self.read_tree().map_or_else(
            || STATUS_UNKNOWN.to_string(),
            |t| t.status_to_restore(&self.session),
        )
    }
}

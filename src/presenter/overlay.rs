//! Opens the overlay of a page: a file, or the page of a local server.

use super::{
    OpenResult, PANEL_WIDTH, PresentError, Reply, Runner, TerminalPresenter, failure_text,
};

/// The height of the panel of a live page as a percentage of the session.
const LIVE_SIZE_PERCENT: &str = "80";

impl<R: Runner> TerminalPresenter<R> {
    /// The id of the terminal session.
    #[must_use]
    pub fn session(&self) -> &str {
        &self.session
    }

    /// Shows a page of a local server and returns the page id. The panel keeps its size, because
    /// the page of a server cannot change it.
    ///
    /// # Errors
    ///
    /// Returns [`PresentError`] as [`super::Presenter::open`] does.
    pub fn open_url(&self, url: &str) -> Result<String, PresentError> {
        self.open_overlay(
            &["--url".into(), url.into(), "--chromeless".into()],
            LIVE_SIZE_PERCENT,
        )
    }

    /// Runs `overlay open` for the page that `source` names and reads the page id from its output.
    pub(super) fn open_overlay(
        &self,
        source: &[String],
        size_percent: &str,
    ) -> Result<String, PresentError> {
        let mut args = vec!["session".to_string(), "overlay".into(), "open".into()];
        args.extend_from_slice(source);
        args.extend(
            [
                "--js",
                "--size-percent",
                size_percent,
                "--width",
                PANEL_WIDTH,
                "--json",
                "--target",
                &self.session,
            ]
            .map(String::from),
        );
        let out = self.run(&args)?;
        // With `--json` an error is printed as JSON on stdout, so read stdout whatever
        // the exit code is.
        let reply = serde_json::from_str::<Reply<OpenResult>>(out.stdout.trim());
        if out.success {
            return match reply {
                Ok(Reply {
                    ok: Some(true) | None,
                    result: Some(r),
                    ..
                }) => Ok(r.page_id),
                Ok(_) => Err(PresentError::Failed(format!(
                    "overlay open failed: {}",
                    failure_text(reply.as_ref().ok(), &out)
                ))),
                Err(e) => Err(PresentError::Failed(format!(
                    "unexpected overlay open output: {e}"
                ))),
            };
        }
        let err = failure_text(reply.as_ref().ok(), &out);
        let slot_taken = [err.as_str(), out.stderr.as_str(), out.stdout.as_str()]
            .iter()
            .any(|t| t.contains("overlay already open") || t.contains("overlay hidden"));
        Err(if slot_taken {
            PresentError::Unavailable(format!(
                "the overlay slot of the {} session is taken ({err}); \
                 close the open overlay and try again",
                self.terminal.name
            ))
        } else {
            PresentError::Failed(format!("overlay open failed: {err}"))
        })
    }
}

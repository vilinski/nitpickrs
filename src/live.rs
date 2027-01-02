//! The live review: the page stays open while the agent edits the plan.
//!
//! The agent runs `nitpickrs review FILE` again and again. The first call starts a server as a
//! separate process outside of the process tree of the agent, which opens the overlay. With `--http` the caller opens the page instead. Each call ends when the user commits messages,
//! approves the plan or closes the page. The server lives until a call got the end of the review, and
//! at most 10 minutes after this end.
//!
//! - `state` holds the plan, the messages and the rules. It does no input or output.
//! - `place` finds the block of a message after an edit.
//! - `server` connects the state with the file, the page, the terminal and the calls.
//! - `screen` is the place of the page: the overlay, or a web view of the caller.
//! - `client` is the call of the agent.
//! - `registry` is the file that tells a later call where the server is.

mod client;
mod place;
mod registry;
mod screen;
mod server;
mod state;

pub use client::{detach, review};
pub use server::serve;

/// What a call prints, and its exit code.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Printed {
    /// 1 line of compact JSON.
    pub line: String,
    /// The process exit code.
    pub code: u8,
    /// A message for people on stderr.
    pub warning: Option<String>,
}

/// The reply of the server to a call.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Reply {
    /// The call ends with this output.
    End(Printed),
    /// Another call waits for the same plan.
    Busy,
    /// The user approved an older version of the plan. This review is over: start a new one.
    Over,
}

//! nitpickrs: interactive dialogs and annotation for coding agents.
//!
//! A coding agent calls the CLI to ask a human a question (`ask`)
//! or to get the notes of a human on a markdown plan (`review`).
//! The human answers or writes notes in an HTML page and the result comes back as compact JSON.
//!
//! The library holds the parser for the `ask` input format (see [`question`]),
//! the page renderer (see [`page`]), the answer mapping (see [`answer`]),
//! the terminal and HTTP presenters (see [`presenter`]) and the ask and review flow (see [`flow`]).
//! The markdown renderer for the plan review gives each block an address (see [`markdown`]).
//! A Mermaid block renders to a cleaned inline SVG with an address for each node and edge (see [`diagram`]).
//! The notes of an earlier review run find their blocks in the new document (see [`earlier`]).
//! The review page shows the document, the earlier notes and the queue of new notes (see [`review`]).

pub mod answer;
pub mod diagram;
pub mod earlier;
pub mod flow;
pub mod markdown;
pub mod page;
pub mod presenter;
pub mod question;
pub mod review;

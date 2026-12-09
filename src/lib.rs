//! nitpickrs: interactive dialogs and annotation for coding agents.
//!
//! A coding agent calls the CLI to ask a human a question.
//! The human answers in an HTML page and the answer comes back as compact JSON.
//!
//! This crate part holds the parser for the `ask` input format (see [`question`]),
//! the page renderer (see [`page`]) and the answer mapping (see [`answer`]).

pub mod answer;
pub mod flow;
pub mod page;
pub mod presenter;
pub mod question;

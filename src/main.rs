//! The `nitpickrs` command line.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand};
use nitpickrs::answer::Outcome;
use nitpickrs::flow::{self, FlowError};
use nitpickrs::presenter::{self, HttpPresenter, TerminalPresenter};
use nitpickrs::{earlier, markdown, page, question, review};

const POLL_INTERVAL: Duration = Duration::from_millis(500);
const NO_TERMINAL: &str =
    "nitpickrs: no agterm or ngterm session found (AGTERM_SESSION_ID or NGTERM_SESSION_ID)";

#[derive(Parser)]
#[command(
    version,
    about = "Interactive dialogs and plan review for coding agents"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show a question page in the terminal overlay and print the answer as JSON
    Ask {
        /// The question file
        file: PathBuf,
        /// Countdown in seconds. Typing in the answer restarts it. On a page with
        /// several questions, selecting an option restarts it too.
        /// Click the time to pause or continue. A round lasts at most the larger
        /// of this value and 600 seconds, excluding pauses. When time runs out
        /// with text in progress, you have 30 seconds to reopen the page with your text.
        #[arg(long, default_value_t = 90)]
        timeout: u64,
        /// Serve the page on 127.0.0.1 instead of the terminal overlay. Needs no terminal
        /// session. The line `nitpickrs: page <url>` on stderr has the address. Open it in only
        /// 1 place at a time. Send, Escape or the end of the time on the open page ends the
        /// command. If nobody opens the page, or it is closed before that, no limit
        /// ends the command: the caller must stop it.
        #[arg(long)]
        http: bool,
    },
    /// Show a markdown file in the terminal overlay, collect notes and print them as JSON
    Review {
        /// The markdown file
        file: PathBuf,
        /// Countdown in seconds. Changing a note restarts it.
        /// Click the time to pause or continue. A round lasts at most the larger
        /// of this value and 600 seconds, excluding pauses. When time runs out
        /// with text in progress, you have 30 seconds to reopen the page with your text.
        #[arg(long, default_value_t = 600)]
        timeout: u64,
        /// Seconds without typing, clicking, selecting or scrolling until the page sends
        /// its notes. A draft gives you 30 seconds to reopen the page.
        #[arg(long, default_value_t = 240, value_parser = clap::value_parser!(u64).range(1..))]
        idle: u64,
        /// The JSON output of an earlier `review` run; its notes are shown read-only
        /// and are not in the new output
        #[arg(long)]
        notes: Option<PathBuf>,
        /// Serve the page on 127.0.0.1 instead of the terminal overlay. Needs no terminal
        /// session. The line `nitpickrs: page <url>` on stderr has the address. Open it in only
        /// 1 place at a time. Send, Escape or the end of the time on the open page ends the
        /// command. If nobody opens the page, or it is closed before that, no limit
        /// ends the command: the caller must stop it.
        #[arg(long)]
        http: bool,
    },
}

/// An error message for stderr and the exit code that goes with it.
struct Failure {
    message: String,
    code: u8,
}

impl Failure {
    fn new(message: String, code: u8) -> Self {
        Self { message, code }
    }
}

impl From<FlowError> for Failure {
    fn from(e: FlowError) -> Self {
        Self::new(format!("nitpickrs: {e}"), e.exit_code())
    }
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => {
            // Clap would exit with 2 on a usage error, and 2 means "dismissed".
            let _ = err.print();
            return ExitCode::from(u8::from(err.use_stderr()));
        }
    };
    let printed = run(cli.command).and_then(|outcome| {
        let json = outcome
            .to_json()
            .map_err(|e| Failure::new(format!("nitpickrs: cannot write the result: {e}"), 1))?;
        println!("{json}");
        Ok(outcome.exit_code())
    });
    match printed {
        Ok(code) => ExitCode::from(code),
        Err(f) => {
            eprintln!("{}", f.message);
            ExitCode::from(f.code)
        }
    }
}

fn terminal_presenter() -> Result<TerminalPresenter<presenter::SystemRunner>, Failure> {
    presenter::detect(|k| std::env::var(k).ok())
        .map(|(t, s)| {
            // An empty value counts as not set.
            let pane = t
                .pane_var
                .and_then(|v| std::env::var(v).ok())
                .filter(|p| !p.is_empty());
            TerminalPresenter::new(t, s, pane)
        })
        .ok_or_else(|| Failure::new(NO_TERMINAL.into(), 3))
}

/// Reads a text file, or fails with exit code 1.
fn read_input(file: &Path) -> Result<String, Failure> {
    std::fs::read_to_string(file)
        .map_err(|e| Failure::new(format!("nitpickrs: cannot read {}: {e}", file.display()), 1))
}

fn run(cmd: Cmd) -> Result<Outcome, Failure> {
    match cmd {
        Cmd::Review {
            file,
            timeout,
            idle,
            notes,
            http,
        } => {
            let src = read_input(&file)?;
            let earlier_notes = match &notes {
                Some(path) => earlier::parse(&read_input(path)?)
                    .map_err(|e| Failure::new(format!("nitpickrs: {}: {e}", path.display()), 1))?,
                None => Vec::new(),
            };
            let doc = markdown::render(&src);
            let placed = earlier::place(&doc, earlier_notes);
            let title = file
                .file_name()
                .map_or_else(|| file.to_string_lossy(), |n| n.to_string_lossy());
            let render =
                |kept: Option<&str>| review::render(&title, &doc, &placed, timeout, idle, kept);
            Ok(if http {
                flow::review(&mut HttpPresenter::new(), render, POLL_INTERVAL)
            } else {
                flow::review(&mut terminal_presenter()?, render, POLL_INTERVAL)
            }?)
        }
        Cmd::Ask {
            file,
            timeout,
            http,
        } => {
            let src = read_input(&file)?;
            let dir = file.parent().unwrap_or(Path::new(""));
            let questions = question::parse_in(&src, dir)
                .map_err(|e| Failure::new(format!("nitpickrs: {}: {e}", file.display()), 1))?;
            let count = questions.len();
            let render = |kept: Option<&str>| page::render(&questions, timeout, kept);
            Ok(if http {
                flow::ask(&mut HttpPresenter::new(), render, count, POLL_INTERVAL)
            } else {
                flow::ask(&mut terminal_presenter()?, render, count, POLL_INTERVAL)
            }?)
        }
    }
}

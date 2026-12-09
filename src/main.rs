//! The `nitpickrs` command line.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand};
use nitpickrs::answer::Outcome;
use nitpickrs::flow::{self, FlowError};
use nitpickrs::presenter::{self, TerminalPresenter};
use nitpickrs::{page, question};

const POLL_INTERVAL: Duration = Duration::from_millis(500);
const NO_TERMINAL: &str =
    "nitpickrs: no agterm or ngterm session found (AGTERM_SESSION_ID or NGTERM_SESSION_ID)";

#[derive(Parser)]
#[command(version, about = "Interactive dialogs for coding agents")]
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
        /// Seconds to wait for the answer before it returns `pending`
        #[arg(long, default_value_t = 90)]
        timeout: u64,
    },
    /// Fetch the answer of a page that `ask` left pending
    Wait {
        /// The page id from the `pending` output
        page_id: String,
        /// Seconds to wait for the answer before it returns `pending` again
        #[arg(long, default_value_t = 90)]
        timeout: u64,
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
        .map(|(t, s)| TerminalPresenter::new(t, s))
        .ok_or_else(|| Failure::new(NO_TERMINAL.into(), 3))
}

fn run(cmd: Cmd) -> Result<Outcome, Failure> {
    match cmd {
        Cmd::Ask { file, timeout } => {
            let src = std::fs::read_to_string(&file).map_err(|e| {
                Failure::new(format!("nitpickrs: cannot read {}: {e}", file.display()), 1)
            })?;
            let q = question::parse(&src)
                .map_err(|e| Failure::new(format!("nitpickrs: {}: {e}", file.display()), 1))?;
            let mut p = terminal_presenter()?;
            let html = page::render(&q);
            Ok(flow::ask(
                &mut p,
                &html,
                Duration::from_secs(timeout),
                POLL_INTERVAL,
            )?)
        }
        Cmd::Wait { page_id, timeout } => {
            let mut p = terminal_presenter()?;
            Ok(flow::wait_page(
                &mut p,
                &page_id,
                Duration::from_secs(timeout),
                POLL_INTERVAL,
            )?)
        }
    }
}

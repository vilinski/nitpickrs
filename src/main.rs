//! The `nitpickrs` command line.

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand};
use nitpickrs::answer::Outcome;
use nitpickrs::flow::{self, FlowError};
use nitpickrs::live::Printed;
use nitpickrs::presenter::{self, HttpPresenter, PresentError, TerminalPresenter};
use nitpickrs::{live, markdown::discussion, page, question};

mod clean;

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
    /// Remove resolved discussions and marked deletions from the plan in place.
    /// Open discussions stop cleanup. The result is one line of JSON.
    Clean {
        /// The Markdown file
        file: PathBuf,
    },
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
    /// Discuss a markdown file with the user on a page that stays open.
    /// The command ends when the user commits messages and prints them as 1 line of JSON with
    /// `"status":"noted"`. Edit the file and run the same command again: the open page shows the
    /// new text. `reviewed` means that the user approved, `dismissed` that the user closed the page.
    Review {
        /// The markdown file
        file: PathBuf,
        /// Serve the page on 127.0.0.1 instead of the terminal overlay. Needs no terminal
        /// session. Each call prints the line `nitpickrs: page <url>` on stderr, until the review
        /// is over. Each address works for 1 request only, and a second request ends the review.
        /// The page stays open between the calls, so open a new address only if the page is not open.
        /// The review ends with `dismissed` about 5 seconds after the user closed the page. It can
        /// take 10 minutes if the browser had stopped the page in the background.
        #[arg(long)]
        http: bool,
    },
    /// The server of a live review. `review` starts it.
    #[command(hide = true)]
    ServeReview {
        /// The full path of the markdown file
        file: PathBuf,
        /// The caller shows the page
        #[arg(long)]
        http: bool,
        /// This process is the server. Without it, the process starts the server and ends
        #[arg(long)]
        detached: bool,
    },
}

/// An error message for stderr and the exit code that goes with it.
struct Failure {
    message: String,
    code: u8,
}

impl Failure {
    fn file(file: &Path, error: impl std::fmt::Display) -> Self {
        Self::new(format!("nitpickrs: {}: {error}", file.display()), 1)
    }

    fn new(message: String, code: u8) -> Self {
        Self { message, code }
    }
}

impl From<PresentError> for Failure {
    fn from(e: PresentError) -> Self {
        Self::new(format!("nitpickrs: {e}"), e.exit_code())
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
    match run(cli.command) {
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

/// Writes the output of a command.
fn print(printed: &Printed) -> io::Result<()> {
    if let Some(warning) = &printed.warning {
        eprintln!("nitpickrs: {warning}");
    }
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{}", printed.line)?;
    stdout.flush()
}

/// Runs a command, prints its output and returns the exit code.
fn run(cmd: Cmd) -> Result<u8, Failure> {
    let outcome = match cmd {
        Cmd::ServeReview {
            file,
            http,
            detached,
        } => {
            if !detached {
                return live::detach(&file, http)
                    .map(|()| 0)
                    .map_err(|e| Failure::file(&file, e));
            }
            let terminal = if http {
                None
            } else {
                Some(terminal_presenter()?)
            };
            return live::serve(&file, terminal)
                .map(|()| 0)
                .map_err(|e| Failure::file(&file, e));
        }
        Cmd::Review { file, http } => {
            // An invalid plan ends this call only. An open page keeps its last valid version.
            discussion::review(&read_input(&file)?).map_err(|e| Failure::file(&file, e))?;
            let terminal = if http {
                None
            } else {
                Some(terminal_presenter()?)
            };
            let session = terminal.as_ref().map(TerminalPresenter::session);
            return Ok(live::review(&file, session, print)?);
        }
        Cmd::Clean { file } => {
            clean::run(&file).map_err(|e| Failure::file(&file, e))?;
            Outcome::Cleaned
        }
        Cmd::Ask {
            file,
            timeout,
            http,
        } => {
            let src = read_input(&file)?;
            let dir = file.parent().unwrap_or(Path::new(""));
            let questions = question::parse_in(&src, dir).map_err(|e| Failure::file(&file, e))?;
            let count = questions.len();
            let render = |kept: Option<&str>| page::render(&questions, timeout, kept);
            if http {
                flow::ask(&mut HttpPresenter::new(), render, count, POLL_INTERVAL)
            } else {
                flow::ask(&mut terminal_presenter()?, render, count, POLL_INTERVAL)
            }?
        }
    };
    let failed = |e: io::Error| Failure::new(format!("nitpickrs: cannot write the result: {e}"), 1);
    let printed = Printed {
        line: outcome.to_json().map_err(|e| failed(e.into()))?,
        code: outcome.exit_code(),
        warning: None,
    };
    print(&printed).map_err(failed)?;
    Ok(printed.code)
}

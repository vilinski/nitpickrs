//! The call of the agent: finds or starts the server and waits for the user.

use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::de::DeserializeOwned;

use super::registry::{Entry, Registry};
use super::server::Started;
use super::{Printed, Reply};
use crate::presenter::{PresentError, announce};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// How often a call looks for a server. The one that it finds can end before it answers.
const ATTEMPTS: u32 = 3;

/// Waits until the user commits messages, approves the plan or closes the page.
///
/// The first call for a plan in a terminal session opens the page. Without a `session`, each call
/// prints a new address of the page for the caller, until the review is over. `print` writes the
/// output. The server counts it as delivered only after that. Returns the exit code.
///
/// # Errors
///
/// Returns [`PresentError`] when the page cannot be shown, when the server fails, or when
/// another call waits for the same plan, or when `print` fails.
pub fn review(
    file: &Path,
    session: Option<&str>,
    print: impl Fn(&Printed) -> io::Result<()>,
) -> Result<u8, PresentError> {
    let failed = |what: &str, e: &io::Error| PresentError::Failed(format!("{what}: {e}"));
    let plan = file
        .canonicalize()
        .map_err(|e| failed(&format!("cannot find {}", file.display()), &e))?;
    let registry = Registry::open(&plan, session.unwrap_or_default())
        .map_err(|e| failed("cannot use the folder for the review server", &e))?;
    for _ in 0..ATTEMPTS {
        let entry = find_or_start(&registry, &plan, session.is_none())?;
        // Without an address the review or the server is over, and the call finds out which.
        if session.is_none()
            && let Some((_, url)) = ask::<String>(&registry, &entry, "page")?
        {
            announce(&url)?;
        }
        match call(&registry, &entry, &print)? {
            Some(Reply::End(printed)) => return Ok(printed.code),
            Some(Reply::Busy) => return Err(busy()),
            // The server ended just now, or its review is over.
            Some(Reply::Over) | None => registry.remove(&entry.token),
        }
    }
    Err(no_answer())
}

/// The running server of the plan, or a new one. Of several calls at the same time, 1 starts it.
fn find_or_start(registry: &Registry, plan: &Path, http: bool) -> Result<Entry, PresentError> {
    let _lock = registry.starting().map_err(|e| no_folder(&e))?;
    if let Some(entry) = registry.find().map_err(|e| no_folder(&e))? {
        return Ok(entry);
    }
    start(plan, http)?;
    registry
        .find()
        .map_err(|e| no_folder(&e))?
        .ok_or_else(no_answer)
}

/// The running server of the plan.
fn running(registry: &Registry) -> Result<Option<Entry>, PresentError> {
    let _lock = registry.starting().map_err(|e| no_folder(&e))?;
    registry.find().map_err(|e| no_folder(&e))
}

fn no_folder(e: &io::Error) -> PresentError {
    PresentError::Failed(format!("cannot use the folder for the review server: {e}"))
}

fn no_answer() -> PresentError {
    PresentError::Failed("the review server does not answer".into())
}

fn busy() -> PresentError {
    PresentError::Failed("another call already waits for the notes on this plan".into())
}

/// Starts the server process and returns at once.
///
/// The caller is a short process between the call of the agent and the server. When it ends, the
/// server has no parent in the process tree of the agent. So an agent that kills a call with all
/// its descendants does not kill the server.
///
/// # Errors
///
/// Returns an error when the process cannot start. The server prints its own errors on stdout.
pub fn detach(plan: &Path, http: bool) -> io::Result<()> {
    // The server inherits the pipe for its first line.
    Command::new(std::env::current_exe()?)
        .args(["serve-review", "--detached"])
        .args(http.then_some("--http"))
        .arg(plan)
        .spawn()
        .map(drop)
}

/// Starts the server through [`detach`] and waits until its page is open. With `http`, the
/// caller opens the page later.
fn start(plan: &Path, http: bool) -> Result<(), PresentError> {
    let failed =
        |e: io::Error| PresentError::Failed(format!("cannot start the review server: {e}"));
    // The server keeps no pipe of the agent, so the shell of the agent does not wait for it.
    let mut child = Command::new(std::env::current_exe().map_err(failed)?)
        .arg("serve-review")
        .args(http.then_some("--http"))
        .arg(plan)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(failed)?;
    let mut line = String::new();
    if let Some(stdout) = child.stdout.take() {
        BufReader::new(stdout)
            .read_line(&mut line)
            .map_err(failed)?;
    }
    child.wait().map_err(failed)?;
    match serde_json::from_str(&line) {
        Ok(Started::Ready) => Ok(()),
        Ok(Started::Unavailable(text)) => Err(PresentError::Unavailable(text)),
        Ok(Started::Failed(text)) => Err(PresentError::Failed(text)),
        Err(_) => Err(PresentError::Failed(
            "the review server ended at its start".into(),
        )),
    }
}

/// Sends a request and reads the whole reply. `None` when this server does not run any more or has
/// no answer to this request.
fn ask<T: DeserializeOwned>(
    registry: &Registry,
    entry: &Entry,
    route: &str,
) -> Result<Option<(TcpStream, T)>, PresentError> {
    let Ok(mut stream) = TcpStream::connect_timeout(&entry.address, CONNECT_TIMEOUT) else {
        return Ok(None);
    };
    // A server that runs now had the port at the time of the connection, so the token goes to no
    // other program.
    if running(registry)?.as_ref() != Some(entry) {
        return Ok(None);
    }
    let request = format!(
        "POST /{}/{route} HTTP/1.1\r\nHost: {}\r\nContent-Length: 0\r\n\r\n",
        entry.token, entry.address
    );
    let mut text = String::new();
    let read = stream
        .write_all(request.as_bytes())
        .and_then(|()| stream.read_to_string(&mut text));
    if text.starts_with("HTTP/1.1 4") {
        return Ok(None);
    }
    let reply = text
        .split_once("\r\n\r\n")
        .and_then(|(_, body)| serde_json::from_str(body).ok());
    match (reply, read) {
        (Some(reply), _) => Ok(Some((stream, reply))),
        (None, Err(e)) => Err(PresentError::Failed(format!(
            "the connection to the review server failed: {e}"
        ))),
        (None, Ok(_)) => Err(PresentError::Failed("the review server ended".into())),
    }
}

/// Sends the call, waits for the reply and prints the output in it. `None` as in [`ask`].
fn call(
    registry: &Registry,
    entry: &Entry,
    print: &impl Fn(&Printed) -> io::Result<()>,
) -> Result<Option<Reply>, PresentError> {
    let Some((mut stream, reply)) = ask(registry, entry, "wait")? else {
        return Ok(None);
    };
    if let Reply::End(printed) = &reply {
        print(printed)
            .map_err(|e| PresentError::Failed(format!("cannot write the result: {e}")))?;
    }
    // The server waits for this byte: without it, the next call gets the reply again.
    let _ = stream.write_all(b"\n");
    Ok(Some(reply))
}

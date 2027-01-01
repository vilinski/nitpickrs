//! The server of a live review: 1 process for 1 plan in 1 terminal session, or for 1 plan with `--http`.
//!
//! The page and the calls have different tokens, so the page cannot act as the agent.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::registry::Registry;
use super::screen::{Look, Presence, Screen, Tickets};
use super::state::{End, Live, Refusal};
use crate::presenter::{PresentError, SystemRunner, TerminalPresenter};
use crate::review::render;
use crate::wire::{self, Status, accept, drain, read_body, read_head, redirect, reply, token};

mod call;

/// The time between 2 looks at the plan.
const TICK: Duration = Duration::from_millis(200);
/// The number of looks at the plan for 1 look at the overlay, which starts a program.
const TICKS_PER_POLL: u32 = 5;
/// The longest wait of a request of the page for a change.
const LONG_POLL: Duration = Duration::from_secs(25);
/// The time between 2 checks that the other side of a waiting request is alive.
const ALIVE_CHECK: Duration = Duration::from_millis(500);
/// How long the end of the review waits for a call, and how long a server waits for its first page
/// without a call.
const KEEP_END: Duration = Duration::from_secs(600);

/// The line that the server prints when it is ready or cannot start.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Started {
    /// The page is open, or the caller can open it.
    Ready,
    /// As [`PresentError::Unavailable`].
    Unavailable(String),
    /// As [`PresentError::Failed`].
    Failed(String),
}

struct Site {
    /// The only valid `Host`.
    host: String,
    tickets: Mutex<Tickets>,
    page_token: String,
    call_token: String,
    title: String,
    plan: PathBuf,
    live: Mutex<Progress>,
    changed: Condvar,
    screen: Screen,
}

struct Progress {
    review: Live,
    presence: Presence,
    /// The overlay is closed after the end of the review.
    closed: bool,
    /// A call got the end of the review.
    delivered: bool,
    /// Why the server ended the review without the user.
    warning: Option<String>,
}

impl Progress {
    /// Ends the review without the user. The first end counts.
    fn stop(&mut self, warning: Option<String>) {
        if self.review.end().is_none() {
            self.warning = warning;
        }
        self.review.finish(End::Dismissed);
    }

    /// Ends the review when the user closed the page that the caller showed. Without a page and
    /// without a call, nobody needs the server.
    fn check_page(&mut self, now: Instant) {
        if self.presence.is_closed(now) {
            self.stop(None);
        } else if !self.presence.is_known() && self.review.is_left(now, KEEP_END) {
            self.stop(None);
            self.delivered = true;
        }
    }
}

/// The plan file as the watcher sees it. A program that writes a file can empty it first, so only a
/// text that stays the same for 2 looks counts.
#[derive(Default)]
struct Settled(Option<String>);

impl Settled {
    fn look(&mut self, source: Option<String>) -> Option<&str> {
        let same = source == self.0;
        self.0 = source;
        self.0.as_deref().filter(|_| same)
    }
}

/// Locks the value, also after a panic of another thread.
pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs the server until a call got the end of the review, at most 10 minutes after this end.
/// `nitpickrs review` starts it. Without a `terminal`, the caller shows the page.
///
/// It prints 1 line for the program that started it, and then nothing more.
///
/// # Errors
///
/// Returns an error when the server cannot start and cannot print the reason.
pub fn serve(plan: &Path, terminal: Option<TerminalPresenter<SystemRunner>>) -> io::Result<()> {
    // A session of its own: the end of the shell of the agent does not end the server.
    let _ = rustix::process::setsid();
    let started = start(plan, Screen::new(terminal));
    let line = match &started {
        Ok(_) => Started::Ready,
        Err(PresentError::Unavailable(text)) => Started::Unavailable(text.clone()),
        Err(PresentError::Failed(text)) => Started::Failed(text.clone()),
    };
    let line = serde_json::to_string(&line)?;
    let mut stdout = io::stdout().lock();
    let printed = writeln!(stdout, "{line}").and_then(|()| stdout.flush());
    let Ok(started) = started else {
        return printed;
    };
    // The page is open. If the first call is gone, the next call finds this server.
    run(&started.site, &started.page);
    started.registry.remove(&started.site.call_token);
    Ok(())
}

struct Running {
    site: Arc<Site>,
    /// The id of the page in the terminal, or an empty text.
    page: String,
    registry: Registry,
    /// Shows that this process runs.
    _lock: File,
}

fn start(plan: &Path, screen: Screen) -> Result<Running, PresentError> {
    let failed = |e: &dyn std::fmt::Display| PresentError::Failed(e.to_string());
    let source = std::fs::read_to_string(plan).map_err(|e| failed(&e))?;
    let review = Live::new(source, Instant::now()).map_err(|e| failed(&e))?;
    let registry = Registry::open(plan, &screen.session()).map_err(|e| failed(&e))?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .map_err(|e| PresentError::Unavailable(format!("cannot serve the page: {e}")))?;
    let address = listener.local_addr().map_err(|e| failed(&e))?;
    let site = Arc::new(Site {
        host: address.to_string(),
        tickets: Mutex::default(),
        page_token: token().map_err(|e| failed(&e))?,
        call_token: token().map_err(|e| failed(&e))?,
        title: plan
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        plan: plan.to_owned(),
        live: Mutex::new(Progress {
            review,
            presence: Presence::default(),
            closed: false,
            delivered: false,
            warning: None,
        }),
        changed: Condvar::new(),
        screen,
    });
    let shared = Arc::clone(&site);
    thread::Builder::new()
        .spawn(move || accept(&listener, &shared, handle))
        .map_err(|e| failed(&e))?;
    let page = if site.screen.is_web() {
        String::new()
    } else {
        let url = site.new_address().map_err(|e| failed(&e))?;
        site.screen.open(&url)?
    };
    match registry.write(address, &site.call_token) {
        Ok(lock) => Ok(Running {
            site,
            page,
            registry,
            _lock: lock,
        }),
        Err(e) => {
            site.screen.close(&page);
            Err(failed(&e))
        }
    }
}

/// Watches the plan and the page, and closes the page at the end of the review.
fn run(site: &Site, page: &str) {
    let mut ticks = 0;
    let mut failures = 0;
    let mut settled = Settled::default();
    loop {
        let (progress, _) = site
            .changed
            .wait_timeout_while(lock(&site.live), TICK, |p| p.review.end().is_none())
            .unwrap_or_else(PoisonError::into_inner);
        if progress.review.end().is_some() {
            break;
        }
        drop(progress);
        let source = settled.look(std::fs::read_to_string(&site.plan).ok());
        site.change(|p| {
            if let Some(source) = source {
                p.review.update(source);
            }
            p.review.refresh(Instant::now());
            if site.screen.is_web() {
                p.check_page(Instant::now());
            }
        });
        ticks += 1;
        if ticks % TICKS_PER_POLL != 0 {
            continue;
        }
        match site.screen.look(page, &mut failures) {
            Look::Open => {}
            Look::Closed => site.change(|p| p.stop(None)),
            Look::Lost(e) => {
                let warning = format!("the terminal does not show the page: {e}");
                site.change(|p| p.stop(Some(warning)));
            }
        }
    }
    site.screen.close(page);
    site.change(|p| p.closed = true);
    let _ = site
        .changed
        .wait_timeout_while(lock(&site.live), KEEP_END, |p| !p.delivered);
}

impl Site {
    /// Changes the state and wakes each thread that waits for a change.
    fn change<T>(&self, f: impl FnOnce(&mut Progress) -> T) -> T {
        let mut progress = lock(&self.live);
        let before = progress.review.rev();
        let (closed, delivered) = (progress.closed, progress.delivered);
        let result = f(&mut progress);
        if progress.review.rev() != before
            || (progress.closed, progress.delivered) != (closed, delivered)
        {
            self.changed.notify_all();
        }
        result
    }

    /// Reads the plan for a call: the agent has finished its edit. A missing file changes nothing.
    fn reload(&self) -> Option<String> {
        let source = std::fs::read_to_string(&self.plan).ok()?;
        self.change(|p| p.review.update(&source));
        Some(source)
    }

    /// A new address of the page. It works for 1 request.
    fn new_address(&self) -> io::Result<String> {
        let ticket = lock(&self.tickets).issue()?;
        Ok(format!("http://{}/{ticket}/", self.host))
    }

    /// Waits for a change that the page does not have, and answers with the data for it.
    fn next_view(&self, stream: &TcpStream, rev: u64, version: u64) -> Answer {
        let end = Instant::now() + LONG_POLL;
        let mut gone = false;
        let mut progress = lock(&self.live);
        progress.presence.begin();
        while progress.review.rev() == rev && !gone && Instant::now() < end {
            progress = self
                .changed
                .wait_timeout(progress, ALIVE_CHECK)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
            gone = is_gone(stream);
        }
        progress.presence.end(Instant::now(), gone);
        if gone {
            Answer::Done
        } else if progress.review.is_revoked() {
            Refusal::Over.into()
        } else {
            Answer::Send(Status::Ok, wire::JSON, progress.review.view(version))
        }
    }
}

/// Answers 1 request.
fn handle(stream: &TcpStream, site: &Site) -> io::Result<()> {
    let mut reader = BufReader::new(stream);
    match answer(&mut reader, stream, site)? {
        Answer::Done => return Ok(()),
        Answer::Send(status, kind, body) => reply(stream, status, kind, &body)?,
    }
    drain(stream, reader)
}

enum Answer {
    Send(Status, &'static str, String),
    /// The request has its reply.
    Done,
}

impl From<Refusal> for Answer {
    /// The page repeats a message after a conflict, but not after the end of the review.
    fn from(refusal: Refusal) -> Self {
        let status = if refusal == Refusal::Over {
            Status::Gone
        } else {
            Status::Conflict
        };
        Self::Send(status, wire::HTML, refusal.to_string())
    }
}

impl From<Status> for Answer {
    fn from(status: Status) -> Self {
        Self::Send(status, wire::HTML, String::new())
    }
}

fn answer(reader: &mut impl BufRead, stream: &TcpStream, site: &Site) -> io::Result<Answer> {
    let head = match read_head(reader)? {
        Ok(head) => head,
        Err(status) => return Ok(status.into()),
    };
    if head.host != site.host {
        return Ok(Status::Forbidden.into());
    }
    let mut parts = head.path.splitn(3, '/').skip(1);
    let (token, route) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let first = head.method == "GET" && route.is_empty();
    let ticket = first.then(|| lock(&site.tickets).admit(token)).flatten();
    if let Some(unused) = ticket {
        // A second request means that one of the 2 is not from the page of the user.
        if !unused {
            let warning = "the address of the page was opened 2 times, so the review ended";
            site.change(|p| {
                p.review.revoke();
                p.warning = Some(warning.into());
                p.review.finish(End::Dismissed);
            });
            return Ok(Status::NotFound.into());
        }
        redirect(stream, &format!("/{}/", site.page_token))?;
        return Ok(Answer::Done);
    }
    let is_call = token == site.call_token && matches!(route, "wait" | "page");
    let is_view = route.is_empty() || route.starts_with("state/");
    if !is_call && token != site.page_token {
        return Ok(Status::NotFound.into());
    }
    if let Err(status) = head.check(if is_view { "GET" } else { "POST" }) {
        return Ok(status.into());
    }
    let body = match read_body(reader, head.length)? {
        Ok(body) => body,
        Err(status) => return Ok(status.into()),
    };
    if is_call && route == "page" {
        return call::address(site);
    }
    if is_call {
        call::wait(stream, site)?;
        return Ok(Answer::Done);
    }
    Ok(page_request(route, &body, stream, site))
}

/// Answers a request of the page.
fn page_request(route: &str, body: &str, stream: &TcpStream, site: &Site) -> Answer {
    let json = |body| Answer::Send(Status::Ok, wire::JSON, body);
    if lock(&site.live).review.is_revoked() {
        return Refusal::Over.into();
    }
    match route {
        "" => {
            lock(&site.live).presence.load(Instant::now());
            Answer::Send(Status::Ok, wire::HTML, render(&site.title))
        }
        "note" => serde_json::from_str(body).map_or_else(
            |_| Status::BadRequest.into(),
            |message| match site.change(|p| p.review.send(message)) {
                Ok(rev) => json(rev.to_string()),
                Err(e) => e.into(),
            },
        ),
        "approve" => {
            let Ok(version) = body.parse() else {
                return Status::BadRequest.into();
            };
            // The agent can have changed the file after the last look at it.
            let source = std::fs::read_to_string(&site.plan).unwrap_or_default();
            match site.change(|p| p.review.approve(version, &source)) {
                Ok(()) => json("true".into()),
                Err(e) => e.into(),
            }
        }
        "close" => {
            site.change(|p| p.review.finish(End::Dismissed));
            json("true".into())
        }
        _ => {
            let numbers = route
                .strip_prefix("state/")
                .and_then(|r| r.split_once('/'))
                .and_then(|(rev, version)| Some((rev.parse().ok()?, version.parse().ok()?)));
            numbers.map_or_else(
                || Status::NotFound.into(),
                |(rev, version)| site.next_view(stream, rev, version),
            )
        }
    }
}

/// The other side closed the connection: the page closed, or the shell of the agent stopped the call.
fn is_gone(stream: &TcpStream) -> bool {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1)));
    match stream.peek(&mut [0]) {
        Ok(n) => n == 0,
        Err(e) => !matches!(
            e.kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::Settled;

    #[test]
    fn only_a_text_that_stays_the_same_counts() {
        let mut file = Settled::default();
        let mut look = |text: Option<&str>| file.look(text.map(String::from)).map(String::from);
        assert_eq!(look(Some("plan")), None);
        assert_eq!(look(Some("plan")).as_deref(), Some("plan"));
        // A program empties the file before it writes the new text.
        assert_eq!(look(Some("")), None);
        assert_eq!(look(Some("new")), None);
        assert_eq!(look(Some("new")).as_deref(), Some("new"));
        assert_eq!(look(None), None);
        assert_eq!(look(None), None);
    }
}

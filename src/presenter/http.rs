//! The HTTP presenter of `ask`: serves the page on 127.0.0.1 and reads the result from a POST.
//!
//! It is for a caller that shows the page itself, for example a bb plugin, so it needs no
//! terminal session. The address of the page goes to stderr as `nitpickrs: page <url>`.
//!
//! The address has a random token. A request with another path gets 404, and a request with
//! another `Host` gets 403, so a page of a foreign site cannot read the page or answer it.

use std::io::{self, BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;

use super::{PageState, PresentError, Presenter};
use crate::wire::{self, Head, Status, accept, drain, read_body, read_head, reply, token};

/// A presenter that serves the page on 127.0.0.1.
///
/// The page owns the countdown. A page that nobody opens, or that is closed before a result,
/// never ends. Each open copy has its own countdown, and the first result counts.
/// The server runs until the program ends.
#[derive(Debug, Default)]
pub struct HttpPresenter {
    /// The result of the open page. The server sends at most one.
    result: Option<Receiver<PageState>>,
}

impl HttpPresenter {
    /// A presenter without a page.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

/// Tells the caller the address of the page on stderr.
pub(crate) fn announce(url: &str) -> Result<(), PresentError> {
    let mut stderr = io::stderr().lock();
    stderr
        .write_all(format!("nitpickrs: page {url}\n").as_bytes())
        .and_then(|()| stderr.flush())
        .map_err(|e| PresentError::Failed(format!("cannot print the page address: {e}")))
}

impl Presenter for HttpPresenter {
    fn open(&mut self, html: &str) -> Result<String, PresentError> {
        let (url, result) = serve(html, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .map_err(|e| PresentError::Unavailable(format!("cannot serve the page: {e}")))?;
        announce(&url)?;
        self.result = Some(result);
        Ok(url)
    }

    fn poll(&mut self, _page: &str) -> Result<PageState, PresentError> {
        match self.result.as_ref().map(Receiver::try_recv) {
            Some(Ok(state)) => Ok(state),
            Some(Err(TryRecvError::Empty)) => Ok(PageState::Open),
            Some(Err(TryRecvError::Disconnected)) | None => {
                Err(PresentError::Failed("the page server does not run".into()))
            }
        }
    }

    /// Does nothing: the caller that shows the page also closes it.
    fn close_overlay(&mut self, _page: &str) {}

    /// Does nothing: the page has no temp files.
    fn close(&mut self, _page: &str) {}

    /// Does nothing: there is no terminal session with a status.
    fn signal_waiting(&mut self) {}

    /// Does nothing: there is no terminal session with a status.
    fn clear_waiting(&mut self) {}

    /// Always false: there is no native dialog, so the end of the time ends the run.
    fn ask_again(&mut self) -> bool {
        false
    }
}

/// One page and the place for its result.
struct Site {
    /// The only valid `Host`: the address of the server.
    host: String,
    /// The path of the page: `/<token>/`.
    path: String,
    html: String,
    /// True after the first result. A later POST gets 409.
    taken: AtomicBool,
    result: Sender<PageState>,
}

/// Starts the server and returns the address of the page and its result.
fn serve(html: &str, address: SocketAddr) -> io::Result<(String, Receiver<PageState>)> {
    let path = format!("/{}/", token()?);
    let listener = TcpListener::bind(address)?;
    let host = listener.local_addr()?.to_string();
    let url = format!("http://{host}{path}");
    let (sender, result) = channel();
    let site = Arc::new(Site {
        host,
        path,
        html: html.to_owned(),
        taken: AtomicBool::new(false),
        result: sender,
    });
    thread::Builder::new().spawn(move || accept(&listener, &site, handle))?;
    Ok((url, result))
}

/// What a valid request asks for.
enum Action {
    Page,
    Submit,
    Close,
}

/// Answers one request. The connection closes after the reply.
fn handle(stream: &TcpStream, site: &Site) -> io::Result<()> {
    let mut reader = BufReader::new(stream);
    let (status, state) = match read_state(&mut reader, site)? {
        Ok(Some(_)) if site.taken.swap(true, Ordering::SeqCst) => (Status::Conflict, None),
        Ok(state) => (Status::Ok, state),
        Err(status) => (status, None),
    };
    let is_page = status == Status::Ok && state.is_none();
    let replied = reply(
        stream,
        status,
        wire::HTML,
        if is_page { &site.html } else { "" },
    );
    // The program can end as soon as it has the result, so the reply goes out first.
    // The answer of the human also counts when the reply is lost.
    if let Some(state) = state {
        let _ = site.result.send(state);
    }
    replied?;
    drain(stream, reader)
}

/// Reads a request: the state that it sets, `None` for the page itself, or the refusal.
fn read_state(
    reader: &mut impl BufRead,
    site: &Site,
) -> io::Result<Result<Option<PageState>, Status>> {
    let action = match read_head(reader)?.and_then(|head| Ok((route(&head, site)?, head.length))) {
        Ok((Action::Submit, length)) => {
            return Ok(read_body(reader, length)?.map(|value| Some(PageState::Submitted(value))));
        }
        Ok((action, _)) => action,
        Err(status) => return Ok(Err(status)),
    };
    Ok(Ok(
        matches!(action, Action::Close).then_some(PageState::Dismissed)
    ))
}

/// Checks the address, the token, the method and the size, in this order.
fn route(head: &Head, site: &Site) -> Result<Action, Status> {
    if head.host != site.host {
        return Err(Status::Forbidden);
    }
    let action = match head.path.strip_prefix(&site.path) {
        Some("") => Action::Page,
        Some("submit") => Action::Submit,
        Some("close") => Action::Close,
        _ => return Err(Status::NotFound),
    };
    let method = match action {
        Action::Page => "GET",
        Action::Submit | Action::Close => "POST",
    };
    head.check(method)?;
    Ok(action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_taken_address_is_an_error() {
        let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = taken.local_addr().unwrap();
        assert_eq!(
            serve("", address).unwrap_err().kind(),
            io::ErrorKind::AddrInUse
        );
    }

    #[test]
    fn a_page_that_is_not_open_is_an_error() {
        let error = HttpPresenter::new().poll("x").unwrap_err();
        assert_eq!(error.exit_code(), 1);
    }
}

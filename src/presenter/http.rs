//! The HTTP presenter: serves the page on 127.0.0.1 and reads the result from a POST.
//!
//! It is for a caller that shows the page itself, for example a bb plugin, so it needs no
//! terminal session. The address of the page goes to stderr as `nitpickrs: page <url>`.
//!
//! The address has a random token. A request with another path gets 404, and a request with
//! another `Host` gets 403, so a page of a foreign site cannot read the page or answer it.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;
use std::time::Duration;

use super::{PageState, PresentError, Presenter};

/// The most bytes of the request line and the headers.
const MAX_HEAD: u64 = 16 * 1024;
/// The most bytes of a request body.
const MAX_BODY: u64 = 1024 * 1024;
/// The longest wait for the next bytes of a client.
const IO_TIMEOUT: Duration = Duration::from_secs(10);
/// The longest wait for the client to close the connection after the reply.
const LINGER: Duration = Duration::from_secs(1);
/// The wait after a failed accept, so that a lasting error does not use a full processor core.
const ACCEPT_RETRY: Duration = Duration::from_millis(50);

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

impl Presenter for HttpPresenter {
    fn open(&mut self, html: &str) -> Result<String, PresentError> {
        let (url, result) = serve(html, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .map_err(|e| PresentError::Unavailable(format!("cannot serve the page: {e}")))?;
        let mut stderr = io::stderr().lock();
        stderr
            .write_all(format!("nitpickrs: page {url}\n").as_bytes())
            .and_then(|()| stderr.flush())
            .map_err(|e| PresentError::Failed(format!("cannot print the page address: {e}")))?;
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
    thread::Builder::new().spawn(move || accept(&listener, &site))?;
    Ok((url, result))
}

/// 128 random bits of the operating system as hex digits.
fn token() -> io::Result<String> {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(format!("{:032x}", u128::from_ne_bytes(bytes)))
}

/// Gives each connection its own thread: a browser also opens connections that stay silent.
fn accept(listener: &TcpListener, site: &Arc<Site>) {
    for stream in listener.incoming() {
        let started = stream.and_then(|stream| {
            let site = Arc::clone(site);
            thread::Builder::new().spawn(move || {
                // A lost connection ends only this request. The page can send again.
                let _ = handle(&stream, &site);
            })
        });
        if started.is_err() {
            thread::sleep(ACCEPT_RETRY);
        }
    }
}

/// The status line of a reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Ok,
    BadRequest,
    Forbidden,
    NotFound,
    MethodNotAllowed,
    Conflict,
    LengthRequired,
    TooLarge,
}

impl Status {
    const fn line(self) -> &'static str {
        match self {
            Self::Ok => "200 OK",
            Self::BadRequest => "400 Bad Request",
            Self::Forbidden => "403 Forbidden",
            Self::NotFound => "404 Not Found",
            Self::MethodNotAllowed => "405 Method Not Allowed",
            Self::Conflict => "409 Conflict",
            Self::LengthRequired => "411 Length Required",
            Self::TooLarge => "413 Content Too Large",
        }
    }
}

/// The parts of a request head that the server uses.
#[derive(Debug, Default)]
struct Head {
    method: String,
    path: String,
    host: String,
    length: u64,
    chunked: bool,
}

/// What a valid request asks for.
enum Action {
    Page,
    Submit,
    Close,
}

/// Answers one request. The connection closes after the reply.
fn handle(stream: &TcpStream, site: &Site) -> io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let mut reader = BufReader::new(stream);
    let (status, state) = match read_state(&mut reader, site)? {
        Ok(Some(_)) if site.taken.swap(true, Ordering::SeqCst) => (Status::Conflict, None),
        Ok(state) => (Status::Ok, state),
        Err(status) => (status, None),
    };
    let is_page = status == Status::Ok && state.is_none();
    let replied = reply(stream, status, if is_page { &site.html } else { "" });
    // The program can end as soon as it has the result, so the reply goes out first.
    // The answer of the human also counts when the reply is lost.
    if let Some(state) = state {
        let _ = site.result.send(state);
    }
    replied?;
    // Unread bytes would reset the connection, and the client could lose the reply.
    stream.set_read_timeout(Some(LINGER))?;
    io::copy(&mut reader.take(2 * MAX_BODY), &mut io::sink())?;
    Ok(())
}

/// Reads a request: the state that it sets, `None` for the page itself, or the refusal.
fn read_state(
    reader: &mut impl BufRead,
    site: &Site,
) -> io::Result<Result<Option<PageState>, Status>> {
    let action = match read_head(reader)?.and_then(|head| Ok((route(&head, site)?, head.length))) {
        Ok((Action::Submit, length)) => {
            let mut body = Vec::new();
            reader.take(length).read_to_end(&mut body)?;
            if body.len() as u64 != length {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            return Ok(String::from_utf8(body)
                .map(|value| Some(PageState::Submitted(value)))
                .map_err(|_| Status::BadRequest));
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
    if head.method != method {
        return Err(Status::MethodNotAllowed);
    }
    if head.chunked {
        return Err(Status::LengthRequired);
    }
    if head.length > MAX_BODY {
        return Err(Status::TooLarge);
    }
    Ok(action)
}

/// Reads the request line and the headers.
fn read_head(reader: &mut impl BufRead) -> io::Result<Result<Head, Status>> {
    let mut lines = reader.take(MAX_HEAD);
    let mut next = || -> io::Result<Option<String>> {
        let mut line = Vec::new();
        lines.read_until(b'\n', &mut line)?;
        // No line end: the head is too long, or the client stopped.
        Ok(line
            .ends_with(b"\n")
            .then(|| String::from_utf8_lossy(&line).trim_end().to_owned()))
    };
    let Some(first) = next()? else {
        return Ok(Err(Status::BadRequest));
    };
    let mut parts = first.split(' ');
    let mut head = Head {
        method: parts.next().unwrap_or_default().to_owned(),
        path: parts.next().unwrap_or_default().to_owned(),
        ..Head::default()
    };
    if head.path.is_empty() {
        return Ok(Err(Status::BadRequest));
    }
    loop {
        let Some(line) = next()? else {
            return Ok(Err(Status::BadRequest));
        };
        if line.is_empty() {
            return Ok(Ok(head));
        }
        let Some((name, value)) = line.split_once(':') else {
            return Ok(Err(Status::BadRequest));
        };
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            // Two `Host` headers leave open which one counts.
            "host" if !head.host.is_empty() => return Ok(Err(Status::BadRequest)),
            "host" => value.clone_into(&mut head.host),
            "content-length" => match value.parse() {
                Ok(length) => head.length = length,
                Err(_) => return Ok(Err(Status::BadRequest)),
            },
            "transfer-encoding" => head.chunked = true,
            _ => {}
        }
    }
}

/// Writes the whole reply. `Referrer-Policy` keeps the token out of the links of a plan.
fn reply(mut stream: &TcpStream, status: Status, body: &str) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {}\r\n\
         Content-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Connection: close\r\n\r\n",
        status.line(),
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()?;
    stream.shutdown(Shutdown::Write)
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
    fn each_page_has_its_own_token() {
        let (one, two) = (token().unwrap(), token().unwrap());
        assert_eq!(one.len(), 32);
        assert_ne!(one, two);
    }

    #[test]
    fn a_page_that_is_not_open_is_an_error() {
        let error = HttpPresenter::new().poll("x").unwrap_err();
        assert_eq!(error.exit_code(), 1);
    }
}

//! The small HTTP server parts that `ask --http` and the live review share.
//!
//! Both serve only 127.0.0.1. A request with another `Host` gets 403 and a request with another
//! path gets 404, so a page of a foreign site cannot read a page or answer it.

use std::fs::File;
use std::io::{self, BufRead, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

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

/// The type of a page.
pub(crate) const HTML: &str = "text/html; charset=utf-8";
/// The type of a data reply.
pub(crate) const JSON: &str = "application/json";

/// The status line of a reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    Ok,
    SeeOther,
    BadRequest,
    Forbidden,
    NotFound,
    MethodNotAllowed,
    Conflict,
    Gone,
    LengthRequired,
    TooLarge,
}

impl Status {
    const fn line(self) -> &'static str {
        match self {
            Self::Ok => "200 OK",
            Self::SeeOther => "303 See Other",
            Self::BadRequest => "400 Bad Request",
            Self::Forbidden => "403 Forbidden",
            Self::NotFound => "404 Not Found",
            Self::MethodNotAllowed => "405 Method Not Allowed",
            Self::Conflict => "409 Conflict",
            Self::Gone => "410 Gone",
            Self::LengthRequired => "411 Length Required",
            Self::TooLarge => "413 Content Too Large",
        }
    }
}

/// The parts of a request head that the server uses.
#[derive(Debug, Default)]
pub(crate) struct Head {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) host: String,
    pub(crate) length: u64,
    pub(crate) chunked: bool,
}

impl Head {
    /// Checks the method and the size.
    pub(crate) fn check(&self, method: &str) -> Result<(), Status> {
        if self.method != method {
            return Err(Status::MethodNotAllowed);
        }
        if self.chunked {
            return Err(Status::LengthRequired);
        }
        if self.length > MAX_BODY {
            return Err(Status::TooLarge);
        }
        Ok(())
    }
}

/// 128 random bits of the operating system as hex digits.
pub(crate) fn token() -> io::Result<String> {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(format!("{:032x}", u128::from_ne_bytes(bytes)))
}

/// Gives each connection its own thread: a browser also opens connections that stay silent.
pub(crate) fn accept<S: Send + Sync + 'static>(
    listener: &TcpListener,
    site: &Arc<S>,
    handle: fn(&TcpStream, &S) -> io::Result<()>,
) {
    for stream in listener.incoming() {
        let started = stream.and_then(|stream| {
            let site = Arc::clone(site);
            thread::Builder::new().spawn(move || {
                // A lost connection ends only this request. The page can send again.
                let _ = limit(&stream).and_then(|()| handle(&stream, &site));
            })
        });
        if started.is_err() {
            thread::sleep(ACCEPT_RETRY);
        }
    }
}

fn limit(stream: &TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))
}

/// Reads the request line and the headers.
pub(crate) fn read_head(reader: &mut impl BufRead) -> io::Result<Result<Head, Status>> {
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

/// Reads the whole body as text.
pub(crate) fn read_body(
    reader: &mut impl BufRead,
    length: u64,
) -> io::Result<Result<String, Status>> {
    let mut body = Vec::new();
    reader.take(length).read_to_end(&mut body)?;
    if body.len() as u64 != length {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(String::from_utf8(body).map_err(|_| Status::BadRequest))
}

/// Writes the whole reply.
pub(crate) fn reply(stream: &TcpStream, status: Status, kind: &str, body: &str) -> io::Result<()> {
    send(stream, status, kind, "", body)
}

/// Sends the client to another path of the same server.
pub(crate) fn redirect(stream: &TcpStream, path: &str) -> io::Result<()> {
    let location = format!("Location: {path}\r\n");
    send(stream, Status::SeeOther, HTML, &location, "")
}

/// `Referrer-Policy` keeps the token out of the links of a plan. `header` is a whole line or empty.
fn send(
    mut stream: &TcpStream,
    status: Status,
    kind: &str,
    header: &str,
    body: &str,
) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {}\r\n\
         {header}Content-Type: {kind}\r\n\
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

/// Reads the rest of a request after the reply. Unread bytes would reset the connection, and the
/// client could lose the reply.
pub(crate) fn drain(stream: &TcpStream, reader: impl BufRead) -> io::Result<()> {
    stream.set_read_timeout(Some(LINGER))?;
    io::copy(&mut reader.take(2 * MAX_BODY), &mut io::sink())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::token;

    #[test]
    fn each_page_has_its_own_token() {
        let (one, two) = (token().unwrap(), token().unwrap());
        assert_eq!(one.len(), 32);
        assert_ne!(one, two);
    }
}

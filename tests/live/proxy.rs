//! A small proxy between the web view and the server of a live review. It adds the scenario script
//! to the page, so the program needs no door for tests. All other requests pass unchanged.

use std::fs;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::thread;

/// Starts the proxy and returns its address. The file `target` gets the address of the server
/// when the page opens. The threads end with the test program.
pub fn start(target: PathBuf, scenario: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("start the proxy");
    let host = listener.local_addr().expect("proxy address").to_string();
    let own = host.clone();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (target, scenario, own) = (target.clone(), scenario.clone(), own.clone());
            thread::spawn(move || pass(stream, &target, &scenario, &own));
        }
    });
    host
}

fn pass(mut page: TcpStream, target: &Path, scenario: &str, own: &str) -> io::Result<()> {
    let mut request = Vec::new();
    let head_end = loop {
        let mut part = [0; 4096];
        let n = page.read(&mut part)?;
        if n == 0 {
            return Ok(());
        }
        request.extend_from_slice(&part[..n]);
        if let Some(i) = request.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let head = String::from_utf8_lossy(&request[..head_end]).into_owned();
    let length = head
        .lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse().ok())
        .unwrap_or(0);
    let mut body = request.split_off(head_end);
    while body.len() < length {
        let mut part = [0; 4096];
        let n = page.read(&mut part)?;
        body.extend_from_slice(&part[..n]);
        if n == 0 {
            break;
        }
    }
    let host = fs::read_to_string(target)?;
    let host = host.trim();
    let mut server = TcpStream::connect(host)?;
    server.write_all(head.replace(own, host).as_bytes())?;
    server.write_all(&body)?;
    let mut reply = Vec::new();
    server.read_to_end(&mut reply)?;
    let text = String::from_utf8_lossy(&reply);
    if let Some((head, html)) = text.split_once("\r\n\r\n")
        && html.starts_with("<!DOCTYPE html>")
    {
        let html = format!("{html}{scenario}");
        let head: Vec<String> = head
            .lines()
            .map(|l| {
                if l.starts_with("Content-Length") {
                    format!("Content-Length: {}", html.len())
                } else {
                    l.to_owned()
                }
            })
            .collect();
        return page.write_all(format!("{}\r\n\r\n{html}", head.join("\r\n")).as_bytes());
    }
    page.write_all(&reply)
}

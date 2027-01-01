//! The requests of the calls of the agent.

use std::io::{self, Read as _};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use super::{ALIVE_CHECK, Answer, Site, is_gone, lock};
use crate::live::Reply;
use crate::wire::{self, Status, reply};

/// The longest wait for the end of a call that its shell stopped. It is longer than `ALIVE_CHECK`,
/// because the status of the session also takes time.
const HANDOVER: Duration = Duration::from_secs(2);
/// The longest wait for the byte with which a call confirms the reply.
const CONFIRM: Duration = Duration::from_secs(2);

/// A new address of the page for a caller that shows the page itself. After the end of the review
/// there is no page to open.
pub(super) fn address(site: &Site) -> io::Result<Answer> {
    if !site.screen.is_web() {
        return Ok(Status::NotFound.into());
    }
    if lock(&site.live).review.end().is_some() {
        return Ok(Status::Conflict.into());
    }
    let url = serde_json::to_string(&site.new_address()?)?;
    Ok(Answer::Send(Status::Ok, wire::JSON, url))
}

/// Keeps the call of the agent open until there is something to tell.
pub(super) fn wait(stream: &TcpStream, site: &Site) -> io::Result<()> {
    let answer = |r: &Reply| reply(stream, Status::Ok, wire::JSON, &serde_json::to_string(r)?);
    // The shell can have stopped the last call just now.
    drop(
        site.changed
            .wait_timeout_while(lock(&site.live), HANDOVER, |p| p.review.is_waiting()),
    );
    // The plan comes first: a message that the agent just wrote must not come again.
    let source = site.reload();
    let over = source.is_some_and(|s| lock(&site.live).review.approved_other_text(&s));
    if !site.change(|p| p.review.begin_call(Instant::now())) {
        return answer(&Reply::Busy);
    }
    let mut blocked = false;
    let printed = loop {
        let mut progress = lock(&site.live);
        // The page closes before the last call ends.
        if (progress.review.end().is_none() || progress.closed)
            && let Some(mut printed) = progress.review.output()
        {
            printed.warning.clone_from(&progress.warning);
            break Some((printed, progress.closed));
        }
        if blocked {
            let _ = site.changed.wait_timeout(progress, ALIVE_CHECK);
        } else {
            // The session shows that the agent waits for the user.
            drop(progress);
            site.screen.signal_waiting();
            blocked = true;
        }
        if is_gone(stream) {
            break None;
        }
    };
    site.screen.clear_waiting();
    let (sent, last) = printed.map_or((Ok(()), false), |(printed, last)| {
        let reply = if over {
            Reply::Over
        } else {
            Reply::End(printed)
        };
        (answer(&reply), last)
    });
    let delivered = sent.is_ok() && confirmed(stream);
    site.change(|p| {
        if delivered {
            p.delivered |= last;
        } else {
            p.review.undelivered();
        }
        p.review.end_call(Instant::now());
    });
    sent
}

/// The call has read the reply. A write alone does not prove it: the system accepts the bytes for a
/// process that ends at this moment.
fn confirmed(mut stream: &TcpStream) -> bool {
    stream.set_read_timeout(Some(CONFIRM)).is_ok() && stream.read_exact(&mut [0]).is_ok()
}

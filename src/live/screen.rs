//! Where the page of a live review shows: in the overlay of a terminal, or in a web view that the
//! caller opens itself (`review --http`).

use std::io;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::server::lock;
use crate::presenter::{PageState, PresentError, Presenter as _, SystemRunner, TerminalPresenter};
use crate::wire::token;

/// After this number of failed looks at the overlay, the terminal is gone.
const MAX_FAILURES: u32 = 5;
/// The longest time for a page to load again after its connection broke.
const RELOAD: Duration = Duration::from_secs(5);
/// The longest time between 2 requests of an open page. A browser can stop a page in the
/// background for some minutes, and the connection of this page does not break.
const PAUSE: Duration = Duration::from_secs(600);

/// The terminal with the overlay, or `None` when the caller shows the page.
pub(super) struct Screen {
    terminal: Option<Mutex<TerminalPresenter<SystemRunner>>>,
}

/// What a look at the overlay shows.
pub(super) enum Look {
    Open,
    Closed,
    /// The terminal does not answer.
    Lost(PresentError),
}

impl Screen {
    pub(super) fn new(terminal: Option<TerminalPresenter<SystemRunner>>) -> Self {
        Self {
            terminal: terminal.map(Mutex::new),
        }
    }

    /// The caller shows the page.
    pub(super) const fn is_web(&self) -> bool {
        self.terminal.is_none()
    }

    /// The terminal session, or an empty text.
    pub(super) fn session(&self) -> String {
        self.terminal
            .as_ref()
            .map_or_else(String::new, |t| lock(t).session().to_owned())
    }

    /// Opens the overlay and returns the page id. Does nothing when the caller shows the page.
    pub(super) fn open(&self, url: &str) -> Result<String, PresentError> {
        self.terminal
            .as_ref()
            .map_or_else(|| Ok(String::new()), |t| lock(t).open_url(url))
    }

    /// Looks at the overlay. `failures` counts the failed looks in a row.
    pub(super) fn look(&self, page: &str, failures: &mut u32) -> Look {
        let Some(terminal) = &self.terminal else {
            return Look::Open;
        };
        match lock(terminal).poll(page) {
            Ok(PageState::Open) => *failures = 0,
            Ok(PageState::Dismissed | PageState::Submitted(_)) => return Look::Closed,
            Err(e) => {
                *failures += 1;
                if *failures >= MAX_FAILURES {
                    return Look::Lost(e);
                }
            }
        }
        Look::Open
    }

    pub(super) fn close(&self, page: &str) {
        if let Some(terminal) = &self.terminal {
            lock(terminal).close_overlay(page);
        }
    }

    /// The session shows that the agent waits for the user.
    pub(super) fn signal_waiting(&self) {
        if let Some(terminal) = &self.terminal {
            lock(terminal).signal_waiting();
        }
    }

    pub(super) fn clear_waiting(&self) {
        if let Some(terminal) = &self.terminal {
            lock(terminal).clear_waiting();
        }
    }
}

/// The paths of the addresses that the server gave away. Each one works for 1 request only, because
/// other users of the computer can see the arguments of a command that opens it.
#[derive(Default)]
pub(super) struct Tickets(Vec<(String, bool)>);

impl Tickets {
    /// A new path.
    pub(super) fn issue(&mut self) -> io::Result<String> {
        let ticket = token()?;
        self.0.push((ticket.clone(), false));
        Ok(ticket)
    }

    /// Uses this path: true for the first time, false for a later time, `None` for another path.
    pub(super) fn admit(&mut self, path: &str) -> Option<bool> {
        let (_, used) = self.0.iter_mut().find(|(ticket, _)| ticket == path)?;
        Some(!std::mem::replace(used, true))
    }
}

/// Whether a page is open. No terminal tells it for `--http`, but an open page always has a request
/// for the next change. If this request breaks off, the page closed or loads again. More than 1 page
/// can be open.
#[derive(Default)]
pub(super) struct Presence {
    /// The user opened a page.
    known: bool,
    /// The number of open requests for the next change.
    requests: usize,
    /// 1 time for each page without a request: from this time on, the page counts as closed.
    until: Vec<Instant>,
}

impl Presence {
    /// A page loads.
    pub(super) fn load(&mut self, now: Instant) {
        self.known = true;
        self.until.push(now + PAUSE);
    }

    /// A page asks for the next change. It is the page with the latest time: an older time belongs to
    /// a page that is stopped in the background or closed.
    pub(super) fn begin(&mut self) {
        self.known = true;
        self.requests += 1;
        let latest = (0..self.until.len()).max_by_key(|&i| self.until[i]);
        if let Some(latest) = latest {
            self.until.swap_remove(latest);
        }
    }

    /// The request of a page got its reply, or it broke off.
    pub(super) fn end(&mut self, now: Instant, broken: bool) {
        self.requests -= 1;
        self.until.retain(|until| *until > now);
        self.until.push(now + if broken { RELOAD } else { PAUSE });
    }

    /// The user opened a page.
    pub(super) const fn is_known(&self) -> bool {
        self.known
    }

    /// The user opened a page, and no page is open now.
    pub(super) fn is_closed(&self, now: Instant) -> bool {
        self.known && self.requests == 0 && self.until.iter().all(|until| now >= *until)
    }
}

#[cfg(test)]
mod tests {
    use super::{Instant, PAUSE, Presence, RELOAD, Tickets};

    #[test]
    fn each_ticket_works_1_time() {
        let mut tickets = Tickets::default();
        let (one, two) = (tickets.issue().unwrap(), tickets.issue().unwrap());
        assert_eq!(tickets.admit(&one), Some(true));
        assert_eq!(tickets.admit(&one), Some(false));
        assert_eq!(tickets.admit(&two), Some(true), "an older address works");
        assert_eq!(tickets.admit("other"), None);
    }

    #[test]
    fn a_page_is_closed_when_its_request_breaks_off_and_no_other_comes() {
        let now = Instant::now();
        let mut page = Presence::default();
        assert!(!page.is_known() && !page.is_closed(now + PAUSE));
        page.load(now);
        assert!(page.is_known() && !page.is_closed(now + RELOAD));
        page.begin();
        assert!(!page.is_closed(now + PAUSE * 2), "a request is open");

        // The page loads again: the new request can come before the end of the old one.
        page.begin();
        page.end(now, true);
        assert!(!page.is_closed(now + PAUSE));
        page.end(now, false);
        assert!(!page.is_closed(now + RELOAD * 2), "between 2 requests");
        page.begin();
        page.end(now, true);
        assert!(!page.is_closed(now + RELOAD / 2));
        assert!(page.is_closed(now + RELOAD));
    }

    #[test]
    fn a_page_that_closes_does_not_close_another_page_in_the_background() {
        let now = Instant::now();
        let mut pages = Presence::default();
        for _ in 0..2 {
            pages.load(now);
            pages.begin();
        }
        // The browser stops the first page between 2 requests. The user closes the second one.
        pages.end(now, false);
        pages.end(now, true);
        assert!(!pages.is_closed(now + RELOAD));
        assert!(pages.is_closed(now + PAUSE));
        // The other order, and the second page had some more requests.
        pages.begin();
        pages.begin();
        pages.end(now, false);
        for _ in 0..3 {
            pages.end(now + RELOAD, false);
            pages.begin();
        }
        pages.end(now + RELOAD, true);
        assert!(!pages.is_closed(now + RELOAD * 2));
        assert!(pages.is_closed(now + PAUSE));
    }
}

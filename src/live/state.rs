//! The state of a live review: the plan, the messages and the rules between them.
//!
//! A message is confirmed only when a new version of the plan contains it. Until then the page
//! shows it, and the next call returns it 1 more time.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::Printed;
use super::place::{copies, distance, moved};
use crate::answer::Note;
use crate::markdown::collapse;
use crate::markdown::discussion::{self, Plan};

/// Without a call for this time, the page says that the agent is silent.
const SILENT_AFTER: Duration = Duration::from_secs(120);

/// How far a message is on its way into the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Stage {
    /// No call got it.
    Sent,
    /// 1 call got it.
    Taken,
    /// The next call came, and the plan does not contain the message: return it again.
    #[serde(rename = "taken")]
    Due,
    /// A call got it again.
    #[serde(rename = "taken")]
    TakenAgain,
    /// The agent got it 2 times and did not write it into the plan. Only the page shows it.
    Missed,
}

/// A message of the user that the plan does not contain.
#[derive(Debug, Serialize)]
struct Message {
    /// The page makes the id, so that a repeated request adds no second message.
    id: String,
    #[serde(flatten)]
    note: Note,
    stage: Stage,
    /// The number of copies of this text that the plan had without this message.
    #[serde(skip)]
    copies: usize,
    /// A call got it, or stopped while it got it. Only then can the plan contain it.
    given: bool,
    /// The plan before this edit already had this text at the block of the message.
    #[serde(skip)]
    held: bool,
}

/// Why the server does not do what the user wants now. The text is for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(super) enum Refusal {
    /// The page shows another text than the file.
    #[error("The plan changed. Read the new version, then approve it.")]
    Changed,
    /// The review has its end already.
    #[error("The review is over.")]
    Over,
    /// The plan does not contain this number of messages.
    #[error("{} not in the plan yet. Wait for the agent.", amount(*.0, "message is", "messages are"))]
    Messages(usize),
    /// This number of discussions is open.
    #[error("{} open. The agent must resolve each discussion before you approve.", amount(*.0, "discussion is", "discussions are"))]
    Open(usize),
    /// This number of resolved discussions does not end with a message of the agent.
    #[error("{} no reply of the agent. Wait for the agent.", amount(*.0, "resolved discussion has", "resolved discussions have"))]
    Unanswered(usize),
}

fn amount(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A message as the page sends it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Incoming {
    id: String,
    /// The version of the plan that the address belongs to.
    version: u64,
    at: String,
    quote: Option<String>,
    note: String,
}

/// A note in the output of a call.
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Sent {
    #[serde(flatten)]
    note: Note,
    /// An earlier call returned this note too.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    again: bool,
}

/// The output of a call.
#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
enum Output {
    Noted {
        notes: Vec<Sent>,
    },
    Reviewed {
        notes: [(); 0],
    },
    Dismissed {
        #[serde(skip_serializing_if = "Vec::is_empty")]
        notes: Vec<Sent>,
    },
}

impl Output {
    fn print(&self) -> Printed {
        Printed {
            // These types always serialize: they have only text, flags and lists.
            line: serde_json::to_string(self).unwrap_or_default(),
            code: if matches!(self, Self::Dismissed { .. }) {
                2
            } else {
                0
            },
            warning: None,
        }
    }
}

/// What the page says about the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Agent {
    Waits,
    Works,
    Silent,
}

/// How the review ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum End {
    /// The user approved the plan.
    Approved,
    /// The review ended without approval: the user or the terminal closed the page, or the server
    /// stopped the review.
    Dismissed,
}

/// The data for the page.
#[derive(Serialize)]
struct View<'a> {
    rev: u64,
    version: u64,
    /// Left out when the page has this version.
    #[serde(skip_serializing_if = "Option::is_none")]
    html: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clean: Option<&'a str>,
    messages: &'a [Message],
    agent: Agent,
    /// Approval is possible now.
    ready: bool,
    /// The review is over. Another page or the server can end it.
    #[serde(skip_serializing_if = "Option::is_none")]
    end: Option<End>,
}

/// A live review.
pub(super) struct Live {
    source: String,
    /// The last text with a malformed review mark.
    rejected: Option<String>,
    plan: Plan,
    /// The number of the shown version of the plan.
    version: u64,
    /// The number of the last change of anything that the page shows.
    rev: u64,
    messages: Vec<Message>,
    /// The ids of all messages, also of the confirmed ones.
    ids: Vec<String>,
    /// The messages of the last output with their stages before it.
    handed: Vec<(String, Stage)>,
    waiting: bool,
    last_call: Instant,
    agent: Agent,
    end: Option<End>,
    /// A call got the end, or gets it now.
    told: bool,
    /// Somebody else can have the page, so nobody can use it.
    revoked: bool,
}

impl Live {
    /// Starts a review of this text.
    ///
    /// # Errors
    ///
    /// Returns an error for a malformed review mark.
    pub(super) fn new(source: String, now: Instant) -> Result<Self, discussion::Error> {
        let plan = discussion::review(&source)?;
        Ok(Self {
            source,
            rejected: None,
            plan,
            version: 1,
            rev: 1,
            messages: Vec::new(),
            ids: Vec::new(),
            handed: Vec::new(),
            waiting: false,
            last_call: now,
            agent: Agent::Works,
            end: None,
            told: false,
            revoked: false,
        })
    }

    /// Shows the new text of the file. A text with a malformed review mark changes nothing,
    /// because the agent can be in the middle of an edit.
    pub(super) fn update(&mut self, source: &str) {
        let known = source == self.source || self.rejected.as_deref() == Some(source);
        // After a dismissal the last call still asks which messages the plan contains.
        if self.end == Some(End::Approved) || known {
            return;
        }
        let Ok(plan) = discussion::review(source) else {
            self.rejected = Some(source.to_owned());
            return;
        };
        self.rejected = None;
        let (old, new) = (&self.plan.document.blocks, &plan.document.blocks);
        for message in &mut self.messages {
            let text = message.text();
            message.held =
                copies(&self.plan, &text).any(|p| distance(old, p, &message.note.at) == 0);
            if let Some(at) = moved(old, new, &message.note.at) {
                message.note.at = at;
            }
        }
        self.confirm(&plan);
        source.clone_into(&mut self.source);
        self.plan = plan;
        self.version += 1;
        self.rev += 1;
    }

    /// Adds a message of the user and returns the number of this change.
    ///
    /// # Errors
    ///
    /// Returns [`Refusal::Changed`] when the page shows an older version: its address can name
    /// another block now. The page sends the message again with the new address. Returns
    /// [`Refusal::Over`] when no call can return the message.
    pub(super) fn send(&mut self, message: Incoming) -> Result<u64, Refusal> {
        if self.revoked {
            return Err(Refusal::Over);
        }
        let note = message.note.trim();
        if !note.is_empty() && !self.ids.contains(&message.id) {
            // The page can still be open after the end. `dismissed` returns its last messages.
            if self.told || self.end == Some(End::Approved) {
                return Err(Refusal::Over);
            }
            if message.version != self.version {
                return Err(Refusal::Changed);
            }
            self.ids.push(message.id.clone());
            self.messages.push(Message {
                copies: copies(&self.plan, &collapse(note)).count(),
                given: false,
                held: false,
                id: message.id,
                note: Note {
                    at: message.at,
                    quote: message.quote.filter(|q| !q.trim().is_empty()),
                    note: note.to_owned(),
                },
                stage: Stage::Sent,
            });
            self.rev += 1;
        }
        Ok(self.rev)
    }

    /// Starts a call. False when another call waits. Call [`Live::update`] first: a message in
    /// the new plan must not come again.
    pub(super) fn begin_call(&mut self, now: Instant) -> bool {
        if self.waiting {
            return false;
        }
        for message in &mut self.messages {
            message.stage = match message.stage {
                Stage::Taken => Stage::Due,
                Stage::TakenAgain => Stage::Missed,
                stage => stage,
            };
        }
        self.waiting = true;
        self.rev += 1;
        self.refresh(now);
        true
    }

    /// A call waits.
    pub(super) const fn is_waiting(&self) -> bool {
        self.waiting
    }

    /// No call waits, and the last one ended this time ago.
    pub(super) fn is_left(&self, now: Instant, time: Duration) -> bool {
        !self.waiting && now.duration_since(self.last_call) >= time
    }

    /// Ends a call, also one that the shell of the agent stopped.
    pub(super) fn end_call(&mut self, now: Instant) {
        self.waiting = false;
        self.last_call = now;
        self.refresh(now);
    }

    /// The output for the waiting call, or `None` while there is nothing to tell. Call
    /// [`Live::undelivered`] when the call did not get it.
    pub(super) fn output(&mut self) -> Option<Printed> {
        self.handed.clear();
        self.told = self.end.is_some();
        let output = match self.end {
            Some(End::Approved) => Output::Reviewed { notes: [] },
            Some(End::Dismissed) => Output::Dismissed {
                notes: self.messages.iter().map(Message::sent).collect(),
            },
            None => {
                let mut notes = Vec::new();
                for message in &mut self.messages {
                    let next = match message.stage {
                        Stage::Sent => Stage::Taken,
                        Stage::Due => Stage::TakenAgain,
                        _ => continue,
                    };
                    notes.push(message.sent());
                    self.handed.push((message.id.clone(), message.stage));
                    message.stage = next;
                    message.given = true;
                }
                if notes.is_empty() {
                    return None;
                }
                self.rev += 1;
                Output::Noted { notes }
            }
        };
        Some(output.print())
    }

    /// The call did not get the last output: its messages are as before it.
    pub(super) fn undelivered(&mut self) {
        self.told = false;
        if self.revoked {
            self.end = Some(End::Dismissed);
        }
        for (id, stage) in self.handed.drain(..) {
            if let Some(message) = self.messages.iter_mut().find(|m| m.id == id) {
                message.stage = stage;
            }
        }
        self.rev += 1;
    }

    /// Why the user cannot approve the shown version now. `clean` refuses the same discussions.
    fn obstacle(&self) -> Option<Refusal> {
        let missed = |m: &&Message| m.stage == Stage::Missed;
        let waiting = self.messages.len() - self.messages.iter().filter(missed).count();
        [
            (waiting, Refusal::Messages as fn(usize) -> Refusal),
            (self.plan.open, Refusal::Open),
            (self.plan.unanswered, Refusal::Unanswered),
        ]
        .into_iter()
        .find_map(|(n, refusal)| (n > 0).then(|| refusal(n)))
    }

    /// Approves the version that the page shows. `source` is the text of the file now.
    ///
    /// # Errors
    ///
    /// Returns the reason for the user when approval is not possible.
    pub(super) fn approve(&mut self, version: u64, source: &str) -> Result<(), Refusal> {
        if self.revoked || self.end == Some(End::Dismissed) {
            return Err(Refusal::Over);
        }
        if version != self.version || source != self.source {
            return Err(Refusal::Changed);
        }
        self.obstacle().map_or(Ok(()), Err)?;
        self.finish(End::Approved);
        Ok(())
    }

    /// Ends the review. The first end counts.
    pub(super) fn finish(&mut self, end: End) {
        self.end.get_or_insert(end);
        self.rev += 1;
    }

    /// Somebody else can have the page: nobody can use it from now on, and an approval that no
    /// call got does not count.
    pub(super) fn revoke(&mut self) {
        self.revoked = true;
        if !self.told {
            self.end = None;
        }
    }

    /// Nobody can use the page.
    pub(super) const fn is_revoked(&self) -> bool {
        self.revoked
    }

    /// The end of the review, if it is over.
    pub(super) const fn end(&self) -> Option<End> {
        self.end
    }

    /// The user approved another text than this one.
    pub(super) fn approved_other_text(&self, source: &str) -> bool {
        self.end == Some(End::Approved) && self.source != source
    }

    /// Updates the line about the agent. It also changes by time alone.
    pub(super) fn refresh(&mut self, now: Instant) {
        let agent = if self.waiting {
            Agent::Waits
        } else if now.duration_since(self.last_call) < SILENT_AFTER {
            Agent::Works
        } else {
            Agent::Silent
        };
        if agent != self.agent {
            self.agent = agent;
            self.rev += 1;
        }
    }

    /// The number of the last change.
    pub(super) const fn rev(&self) -> u64 {
        self.rev
    }

    /// The JSON for a page that shows this version of the plan. 0 is a page without a plan.
    pub(super) fn view(&self, version: u64) -> String {
        let new = version != self.version;
        let view = View {
            rev: self.rev,
            version: self.version,
            html: new.then_some(self.plan.document.html.as_str()),
            clean: self.plan.preview.as_deref().filter(|_| new),
            messages: &self.messages,
            agent: self.agent,
            ready: self.obstacle().is_none(),
            end: self.end,
        };
        serde_json::to_string(&view).unwrap_or_default()
    }
}

impl Message {
    /// The text in the form of [`Plan::messages`].
    fn text(&self) -> String {
        collapse(&self.note.note)
    }

    fn sent(&self) -> Sent {
        Sent {
            note: self.note.clone(),
            again: self.stage != Stage::Sent,
        }
    }
}

mod confirm;
#[cfg(test)]
mod tests;

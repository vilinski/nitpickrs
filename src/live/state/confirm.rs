//! Which messages a new version of the plan contains.

use std::cmp::Reverse;
use std::ops::Range;

use super::super::place::{copies, distance, fresh};
use super::{Live, Message};
use crate::markdown::discussion::{Plan, Said, parts};

/// The place of the newest copy of this text, in this discussion or anywhere.
fn newest<'a>(plan: &'a Plan, text: &str, at: Option<&str>) -> Option<(&'a Said, Range<usize>)> {
    let said = plan.messages.iter().rev();
    said.filter(|s| at.is_none_or(|at| s.at == at))
        .find_map(|s| Some((s, parts(&s.lines, text).pop()?)))
}

impl Live {
    /// Removes each message that the new plan contains. An older copy of the same text in the
    /// plan confirms nothing. Of several messages with this text, the nearest one is confirmed.
    /// A message that no call got stays: the agent wrote the same text on its own.
    pub(super) fn confirm(&mut self, plan: &Plan) {
        let mut texts: Vec<String> = self.given().map(|(_, m)| m.text()).collect();
        // The lines of a long message can contain a short one.
        texts.sort_unstable_by_key(|text| (Reverse(text.len()), text.clone()));
        texts.dedup();
        let mut used: Vec<String> = Vec::new();
        for text in texts {
            let count = copies(plan, &text).count();
            let mut places = fresh(&self.plan, plan, &text);
            loop {
                let nearest = self
                    .given()
                    .filter(|(_, m)| m.text() == text)
                    .map(|(i, m)| {
                        let far = |p: &String| distance(&plan.document.blocks, p, &m.note.at);
                        let place = (0..places.len()).min_by_key(|&p| far(&places[p]));
                        (place.map_or(u8::MAX, |p| far(&places[p])), i, place)
                    })
                    // An edit can remove an old copy and add the new one at the same time.
                    .filter(|&(far, i, place)| {
                        let m = &self.messages[i];
                        let free = place.is_some_and(|p| !used.contains(&places[p]));
                        m.copies < count || (far == 0 && !m.held && free)
                    })
                    .min();
                let Some((_, message, place)) = nearest else {
                    break;
                };
                self.messages.remove(message);
                let place = place.map(|p| places.remove(p));
                // These lines confirm no other message.
                if let Some((said, lines)) = newest(plan, &text, place.as_deref()) {
                    for other in &mut self.messages {
                        let parts = parts(&said.lines, &other.text());
                        let shared = |p: &&Range<usize>| p.start < lines.end && lines.start < p.end;
                        let shared = parts.iter().filter(shared).count();
                        // The edit can also have removed an older copy.
                        let all = copies(plan, &other.text()).count();
                        other.copies = all.min(other.copies + shared);
                    }
                }
                used.extend(place);
            }
        }
        for message in self.messages.iter_mut().filter(|m| !m.given) {
            message.copies = copies(plan, &message.text()).count();
        }
    }

    /// The messages that the agent can have, with their places in the list.
    fn given(&self) -> impl Iterator<Item = (usize, &Message)> {
        self.messages.iter().enumerate().filter(|(_, m)| m.given)
    }
}

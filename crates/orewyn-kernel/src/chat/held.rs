//! The chat lines that wait while a plugin that holds chat does not answer
//! ([ADR-3216](../../../../docs/adr/ADR-3216-chat-waits-for-a-plugin-that-holds-it.md)).

use std::collections::VecDeque;

use uuid::Uuid;

use crate::kernel::events::state::Work;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{ChatMessage, ClientAction};

/// The most lines that wait.
const ROOM: usize = 256;
/// The most lines that are tried at once, after a try that the plugins answered.
const BATCH: usize = 32;
/// The ticks between two tries of a plugin that does not answer.
const PAUSE: u64 = 20;
/// The tries after which the oldest line is given up, so that one line that a
/// plugin always fails on does not stop the chat.
const TRIES: u32 = 30;

type Line = (Uuid, ChatMessage);

/// The lines that wait, the oldest first.
#[derive(Debug, Default)]
pub(crate) struct Held {
    lines: VecDeque<Line>,
    /// The lines of the last try that found no answer, older than `lines`.
    failed: Vec<Line>,
    tries: u32,
    next: u64,
    /// Whether lines of the queue are out for a try.
    out: bool,
}

impl Held {
    /// Takes back the lines of a part of the tick.
    pub(crate) fn join(&mut self, part: Self) {
        self.failed.extend(part.failed);
        self.lines.extend(part.lines);
    }

    fn len(&self) -> usize {
        self.lines.len() + self.failed.len()
    }

    /// What to do at `tick`: the lines to try now, and the line to give up.
    fn due(&mut self, tick: u64) -> (Vec<Line>, Option<Line>) {
        if !self.failed.is_empty() {
            for line in self.failed.drain(..).rev() {
                self.lines.push_front(line);
            }
            (self.out, self.next) = (false, tick + PAUSE);
            self.tries += 1;
            if self.tries < TRIES {
                return (Vec::new(), None);
            }
            self.tries = 0;
            return (Vec::new(), self.lines.pop_front());
        }
        if tick < self.next {
            return (Vec::new(), None);
        }
        if std::mem::take(&mut self.out) {
            self.tries = 0;
        }
        let most = if self.tries > 0 { 1 } else { BATCH };
        let now: Vec<Line> = self.lines.drain(..most.min(self.lines.len())).collect();
        self.out = !now.is_empty();
        (now, None)
    }
}

impl State {
    /// Whether a plugin that holds chat gave no answer about a line.
    pub(crate) fn chat_is_held(&self, work: &Work) -> bool {
        work.unanswered.iter().any(|(plugin, _)| {
            let slot = self.routes.slot(plugin).and_then(|i| self.slots.get(i));
            slot.is_some_and(crate::kernel::slot::PluginSlot::holds_chat)
        })
    }

    /// Puts a line that found no answer into the queue.
    pub(crate) fn hold_chat(&mut self, player: EntityId, said: &ChatMessage) {
        let Some(uuid) = self.uuid_of(player) else {
            return;
        };
        let held = &mut self.actions.held_chat;
        if held.len() >= ROOM {
            self.tell_sender(player, "Your message was not sent: too many are waiting");
            return;
        }
        let new = held.tries == 0;
        held.failed.push((uuid, said.clone()));
        if new {
            self.tell_sender(player, "Your message is waiting and will be sent soon");
        }
    }

    /// Queues a new line behind those that wait, so that none overtakes them.
    pub(crate) fn chat_waits(&mut self, player: EntityId, action: &ClientAction) -> bool {
        let ClientAction::Chat(said) = action else {
            return false;
        };
        if self.actions.held_chat.len() == 0 {
            return false;
        }
        let Some(uuid) = self.uuid_of(player) else {
            return false;
        };
        if self.actions.held_chat.len() >= ROOM {
            self.tell_sender(player, "Your message was not sent: too many are waiting");
        } else {
            self.actions.held_chat.lines.push_back((uuid, said.clone()));
            self.tell_sender(player, "Your message is waiting and will be sent soon");
        }
        true
    }

    /// Tries the lines that are due again. A line of a player who left is gone.
    pub(crate) fn release_held_chat(&mut self) {
        let (now, gone) = self.actions.held_chat.due(self.tick);
        if let Some(player) = gone.and_then(|(uuid, _)| self.players.get(&uuid).copied()) {
            self.tell_sender(player, "Your message was not sent");
        }
        for (uuid, said) in now {
            if let Some(player) = self.players.get(&uuid).copied() {
                self.queue_watched(player, ClientAction::Chat(said));
            }
        }
    }

    /// Tells a player what became of a text of theirs.
    pub(crate) fn tell_sender(&mut self, player: EntityId, message: &str) {
        let source = self.source(Some(player));
        self.reply(&source, message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> Line {
        (Uuid::nil(), ChatMessage::plain(text))
    }

    fn texts(lines: &[Line]) -> Vec<&str> {
        lines.iter().map(|(_, said)| said.text.as_str()).collect()
    }

    #[test]
    fn lines_are_tried_in_order_and_one_that_always_fails_is_given_up() {
        let mut held = Held::default();
        held.failed.push(line("bad"));
        held.lines.push_back(line("good"));
        let (mut tick, mut given_up) = (0, None);
        while given_up.is_none() {
            let (now, gone) = held.due(tick);
            assert!(now.is_empty() || texts(&now) == ["bad"], "{now:?}");
            held.failed.extend(now);
            given_up = gone;
            tick += 1;
            assert!(tick < 1000);
        }
        assert_eq!(given_up.map(|(_, said)| said.text), Some("bad".to_owned()));
        assert!(tick > PAUSE * u64::from(TRIES - 1), "{tick}");
        let (now, _) = held.due(tick + PAUSE);
        assert_eq!(texts(&now), ["good"]);
        assert_eq!(held.len(), 0);
    }
}

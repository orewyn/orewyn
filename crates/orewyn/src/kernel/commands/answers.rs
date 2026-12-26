//! The answers of the lines that plugins run, each plugin's share of a tick of them
//! ([ADR-0626](../../../../docs/adr/ADR-0626-command-answers-over-a-share-wait.md)).

use std::collections::VecDeque;

use super::asked::Asked;
use crate::kernel::plugin::HostMessage;
use crate::kernel::tick::State;

/// The most answers that a plugin gets in a tick. Each is a call with a deadline of its own,
/// so this bounds the time they take; the rest wait for the next ticks.
const MAX_ANSWERS: u32 = 64;

impl State {
    /// Gives the plugin the answer of a line or of words, or keeps it for a later tick.
    pub(super) fn answer_asked(&mut self, ask: &Asked, from: &str, payload: Vec<u8>) {
        let message = HostMessage {
            from: from.to_owned(),
            seq: u64::from(ask.tag),
            payload,
        };
        // Behind those that wait already, so that they keep the order of their lines.
        if let Some(waiting) = self.asked.waiting.get_mut(&ask.plugin) {
            waiting.push_back(message);
        } else if self.share_left(&ask.plugin) {
            self.give_answer(&ask.plugin, message);
        } else {
            let waiting = self.asked.waiting.entry(ask.plugin.clone());
            waiting.or_default().push_back(message);
        }
    }

    fn share_left(&self, plugin: &str) -> bool {
        self.asked
            .answered
            .get(plugin)
            .is_none_or(|n| *n < MAX_ANSWERS)
    }

    fn give_answer(&mut self, plugin: &str, message: HostMessage) {
        let found = self
            .slots
            .iter()
            .position(|s| s.on && s.id().as_str() == plugin);
        let Some(slot) = found else {
            return;
        };
        *self.asked.answered.entry(plugin.to_owned()).or_default() += 1;
        if let Ok(out) = self.call_with(slot, |input| input.messages = vec![message]) {
            let raised = self.accept(slot, out);
            self.defer_raised(raised);
        }
        self.apply_ops();
    }

    /// Starts the share of each plugin in a new tick, and gives the answers that waited.
    /// One leaves the queue at a time, so that the queue's bound counts all that wait.
    pub(crate) fn give_waiting_answers(&mut self) {
        self.asked.answered.clear();
        let plugins: Vec<String> = self.asked.waiting.keys().cloned().collect();
        for plugin in plugins {
            while self.share_left(&plugin) {
                let waiting = self.asked.waiting.get_mut(&plugin);
                let Some(message) = waiting.and_then(VecDeque::pop_front) else {
                    break;
                };
                self.give_answer(&plugin, message);
            }
            if self
                .asked
                .waiting
                .get(&plugin)
                .is_some_and(VecDeque::is_empty)
            {
                self.asked.waiting.remove(&plugin);
            }
        }
    }
}

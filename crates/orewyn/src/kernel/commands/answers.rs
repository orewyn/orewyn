//! The answers of the lines that plugins run, each plugin's share of a tick of them
//! ([ADR-0626](../../../../docs/adr/ADR-0626-command-answers-over-a-share-wait.md)).

use super::asked::Asked;
use crate::kernel::plugin::HostMessage;
use crate::kernel::tick::State;

/// The most answers that a plugin gets in a tick. Each is a call with a deadline of its own,
/// so this bounds the time they take; the rest wait for the next ticks.
const MAX_ANSWERS: u32 = 64;

/// The answer of a line or of words, for the plugin that asked.
#[derive(Debug)]
pub(super) struct Answer {
    plugin: String,
    message: HostMessage,
}

impl State {
    /// Gives the plugin the answer of a line or of words, or keeps it for a later tick.
    pub(super) fn answer_asked(&mut self, ask: &Asked, from: &str, payload: Vec<u8>) {
        self.give_answer(Answer {
            plugin: ask.plugin.clone(),
            message: HostMessage {
                from: from.to_owned(),
                seq: u64::from(ask.tag),
                payload,
            },
        });
    }

    fn give_answer(&mut self, answer: Answer) {
        let found = self
            .slots
            .iter()
            .position(|s| s.on && s.id().as_str() == answer.plugin);
        let Some(slot) = found else {
            return;
        };
        let answered = self.asked.answered.entry(answer.plugin.clone());
        let answered = answered.or_default();
        if *answered >= MAX_ANSWERS {
            self.asked.waiting.push_back(answer);
            return;
        }
        *answered += 1;
        let message = answer.message;
        if let Ok(out) = self.call_with(slot, |input| input.messages = vec![message]) {
            let raised = self.accept(slot, out);
            self.defer_raised(raised);
        }
        self.apply_ops();
    }

    /// Starts the share of each plugin in a new tick, and gives the answers that waited.
    pub(crate) fn give_waiting_answers(&mut self) {
        self.asked.answered.clear();
        for answer in std::mem::take(&mut self.asked.waiting) {
            self.give_answer(answer);
        }
    }
}

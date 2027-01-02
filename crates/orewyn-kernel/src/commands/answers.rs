//! Each plugin's share of a tick of the calls that its command lines cause: the answers
//! ([ADR-0638](../../../../docs/adr/ADR-0638-command-answers-over-a-share-wait.md)) and the
//! plugin commands that the lines run
//! ([ADR-0640](../../../../docs/adr/ADR-0640-plugin-commands-of-lines-have-a-share.md)).

use crate::kernel::slot::port::PluginCall;
use std::collections::VecDeque;

use orewyn_shared::world::game_rules::MAX_COMMAND_SEQUENCE_LENGTH;

use super::asked::Asked;
use crate::kernel::plugin::HostMessage;
use crate::kernel::tick::State;

/// The most that `max_command_sequence_length` counts for in the plugin commands that the
/// lines of a plugin run in a tick.
const MOST_CALLS: u32 = 1 << 20;

/// The most answers that a plugin gets in a tick. Each is a call with a deadline of its own,
/// so this bounds the time they take; the rest wait for the next ticks. Those of a function
/// or `execute` that still runs do not wait: its next line may need them.
const MAX_ANSWERS: u32 = 64;

impl State {
    /// Answers a line with its result and the last thing that it told its source.
    pub(super) fn answer_result(
        &mut self,
        ask: &Asked,
        from: &str,
        result: i32,
        said: String,
    ) {
        let words = [ask.tag, result.cast_unsigned(), ask.console];
        let words = words.into_iter().flat_map(u32::to_le_bytes);
        let payload = words.chain(said.into_bytes()).collect();
        self.answer_asked(ask, from, payload);
    }

    /// Gives the plugin the answer of a line or of words, or keeps it for a later tick.
    pub(super) fn answer_asked(&mut self, ask: &Asked, from: &str, payload: Vec<u8>) {
        let message = HostMessage {
            from: from.to_owned(),
            seq: u64::from(ask.tag),
            payload,
        };
        if self.functions.runner.is_some() {
            return self.give_answer(&ask.plugin, message);
        }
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

    /// Counts a plugin command that is about to run against the plugin whose line runs it.
    /// One that no plugin's line runs counts against nobody.
    ///
    /// # Errors
    ///
    /// What the sender is told when the share is spent: the first time only, so that
    /// thousands of lines do not each say it.
    pub(super) fn charge_call(&mut self, world: &str) -> Result<(), String> {
        let Some(plugin) = self.asked.asker().map(str::to_owned) else {
            return Ok(());
        };
        // As many as one sequence of commands may run, which a data pack reaches too.
        let rule = self.rules_of(world).int(MAX_COMMAND_SEQUENCE_LENGTH);
        let most = u32::try_from(rule).unwrap_or(0).min(MOST_CALLS);
        let calls = self.asked.calls.entry(plugin.clone()).or_default();
        if *calls < most {
            *calls += 1;
            return Ok(());
        }
        if *calls > most {
            return Err(String::new());
        }
        *calls += 1;
        tracing::warn!(
            plugin.id = %plugin,
            "a plugin's lines ran too many plugin commands in a tick; more do not run"
        );
        Err("Too many plugin commands in one tick".to_owned())
    }

    fn share_left(&self, plugin: &str) -> bool {
        self.asked
            .answered
            .get(plugin)
            .is_none_or(|n| *n < MAX_ANSWERS)
    }

    fn give_answer(&mut self, plugin: &str, message: HostMessage) {
        let found = self.slots.iter().position(|s| s.id().as_str() == plugin);
        let Some(slot) = found else {
            return;
        };
        if self.slots.get(slot).is_some_and(|s| s.pause.is_paused()) {
            // It waits with the other messages of the plugin.
            let inbox = self.inboxes.entry(plugin.to_owned()).or_default();
            inbox.push(message);
            return;
        }
        *self.asked.answered.entry(plugin.to_owned()).or_default() += 1;
        let out = self.call_with(slot, PluginCall::Tick, |input| {
            input.messages = vec![message];
        });
        let raised = self.accept(slot, out.unwrap_or_default());
        self.defer_raised(raised);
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

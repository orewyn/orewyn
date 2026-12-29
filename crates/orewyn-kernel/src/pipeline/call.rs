//! Calling one plugin copy: pack its queries, call it, take its output.

use crate::kernel::events::chain::{MAX_PAYLOAD, Raise};
use crate::kernel::plugin::{Command, PluginFault, TickInput, TickOutput};
use crate::kernel::tick::State;

use super::jobs::{Job, Kind};
use crate::kernel::writes::{self, Checked};
use orewyn_contracts::logs::{self, Quote};

impl State {
    /// Calls slot `i` alone, with its packed queries and what `fill` adds.
    pub(crate) fn call_with(
        &mut self,
        i: usize,
        kind: Kind,
        fill: impl FnOnce(&mut TickInput) + Send + 'static,
    ) -> Result<TickOutput, PluginFault> {
        let job = Job {
            slot: i,
            kind,
            fill: Box::new(fill),
        };
        self.run_jobs(vec![job]).into_iter().next().map_or_else(
            || Err(PluginFault::Failed("no such slot".to_owned())),
            |(_, r)| r,
        )
    }

    /// Applies what a call that may write has sent and gave back, now, and returns the
    /// events that it raised.
    pub(crate) fn accept(&mut self, i: usize, mut out: TickOutput) -> Vec<Raise> {
        if let Some(slot) = self.slots.get(i) {
            for sent in self.worlds.take_sent(slot.manifest.id.as_str()) {
                sent.add_to(&mut out);
            }
        }
        self.apply_output(i, out)
    }

    /// Applies writes and commands of the plugin in slot `i`. Every event that a plugin
    /// raises comes through here: one that another defines, or over [`MAX_PAYLOAD`], is
    /// dropped.
    pub(crate) fn apply_output(&mut self, i: usize, out: TickOutput) -> Vec<Raise> {
        let Some(slot) = self.slots.get(i) else {
            return Vec::new();
        };
        let id = slot.manifest.id.clone();
        let checked: Vec<Checked> = writes::check(&id, &self.store, &slot.seat.state(), out.writes);
        writes::apply(&mut self.store, &[checked]);
        let mut raised = Vec::new();
        for c in out.commands {
            match c {
                Command::Log { level, message } => logs::line(&id, level, &message),
                Command::Raise { event, payload } => {
                    if self.catalog.definer(&event) != Some(&id) {
                        if let Some(event) = logs::quote(&id, Quote::Refusal, event) {
                            tracing::warn!(
                                plugin.id = %id,
                                plugin.event.id = event,
                                "a plugin raised an event that it does not define; dropped"
                            );
                        }
                    } else if payload.len() > MAX_PAYLOAD {
                        if let Some(event) = logs::quote(&id, Quote::Refusal, event) {
                            tracing::warn!(
                                plugin.id = %id,
                                plugin.event.id = event,
                                "a raised event is over the payload limit; dropped"
                            );
                        }
                    } else {
                        raised.push(Raise {
                            event,
                            world: String::new(),
                            payload,
                        });
                    }
                }
            }
        }
        raised
    }
}

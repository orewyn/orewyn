//! Calling one plugin copy: pack its queries, call it, take its output.

use std::collections::BTreeMap;

use crate::kernel::events::chain::Raise;
use crate::kernel::plugin::{Command, PluginFault, TickInput, TickOutput};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::jobs::Job;
use crate::kernel::writes::{self, Checked};

impl State {
    /// Calls slot `i` alone, with its packed queries and what `fill` adds.
    pub(crate) fn call_with(
        &mut self,
        i: usize,
        fill: impl FnOnce(&mut TickInput) + Send + 'static,
    ) -> Result<TickOutput, PluginFault> {
        let job = Job {
            slot: i,
            fill: Box::new(fill),
        };
        self.run_jobs(vec![job]).into_iter().next().map_or_else(
            || Err(PluginFault::Failed("no such slot".to_owned())),
            |(_, r)| r,
        )
    }

    /// Applies the writes of a call that may write, now, and returns the
    /// events that its commands raised.
    pub(crate) fn accept(&mut self, i: usize, out: TickOutput) -> Vec<Raise> {
        let Some(slot) = self.slots.get(i) else {
            return Vec::new();
        };
        let id = slot.manifest.id.clone();
        let world = slot.world.clone().unwrap_or_default();
        let region = slot.region;
        let rows: BTreeMap<String, &[EntityId]> = slot
            .manifest
            .queries
            .keys()
            .map(|q| (q.clone(), slot.state.rows(q)))
            .collect();
        let checked: Vec<Checked> = writes::check(
            &slot.manifest,
            slot.world.as_deref(),
            &self.store,
            &rows,
            out.writes,
        );
        writes::apply(&mut self.store, &[checked]);
        let mut raised = Vec::new();
        for c in out.commands {
            match c {
                Command::Log { level, message } => log_line(&id, level, &message),
                Command::Raise { event, payload } => raised.push(Raise {
                    event,
                    world: world.clone(),
                    region,
                    payload,
                }),
            }
        }
        raised
    }
}

/// Writes one log line of a plugin.
pub(crate) fn log_line(plugin: &crate::plugin::PluginId, level: u8, message: &str) {
    match level {
        0 => tracing::trace!(%plugin, "{message}"),
        1 => tracing::debug!(%plugin, "{message}"),
        2 => tracing::info!(%plugin, "{message}"),
        3 => tracing::warn!(%plugin, "{message}"),
        _ => tracing::error!(%plugin, "{message}"),
    }
}

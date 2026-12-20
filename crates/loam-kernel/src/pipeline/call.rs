//! Calling one plugin copy: pack its queries, call it, take its output.

use std::collections::BTreeMap;

use loam_plugin::WorldSelect;

use crate::events::chain::Raise;
use crate::plugin::{Command, PluginFault, TickInput, TickOutput};
use crate::store::EntityId;
use crate::tick::State;
use crate::writes::{self, Checked};

impl State {
    /// Calls slot `i` with its packed queries and what `fill` adds.
    pub(crate) fn call_with(
        &mut self,
        i: usize,
        fill: impl FnOnce(&mut TickInput),
    ) -> Result<TickOutput, PluginFault> {
        let tick = self.tick;
        let members = &self.members;
        let Some(slot) = self.slots.get_mut(i) else {
            return Err(PluginFault::Failed("no such slot".to_owned()));
        };
        let (world, select) = (slot.world.clone(), slot.select.clone());
        let visible = |e: EntityId| {
            members.get(&e).map_or_else(
                || world.is_none() && matches!(select, WorldSelect::All),
                |w| {
                    world
                        .as_deref()
                        .map_or_else(|| select.selects(w), |own| own == w)
                },
            )
        };
        let queries = slot
            .state
            .pack(&self.store, &self.handles, &slot.manifest.queries, &visible);
        let mut input = TickInput {
            tick,
            queries,
            ..TickInput::default()
        };
        fill(&mut input);
        let r = slot.instance.tick(&input);
        match &r {
            Err(PluginFault::Trap(why)) => {
                tracing::warn!(plugin = %slot.manifest.id, "trapped: {why}");
            }
            Err(PluginFault::Failed(why)) => {
                tracing::warn!(plugin = %slot.manifest.id, "returned an error: {why}");
            }
            Ok(_) => {}
        }
        r
    }

    /// Applies the writes of a call that may write, now, and returns the
    /// events that its commands raised.
    pub(crate) fn accept(&mut self, i: usize, out: TickOutput) -> Vec<Raise> {
        let Some(slot) = self.slots.get(i) else {
            return Vec::new();
        };
        let id = slot.manifest.id.clone();
        let world = slot.world.clone().unwrap_or_default();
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
                    payload,
                }),
            }
        }
        raised
    }
}

/// Writes one log line of a plugin.
pub(crate) fn log_line(plugin: &loam_plugin::PluginId, level: u8, message: &str) {
    match level {
        0 => tracing::trace!(%plugin, "{message}"),
        1 => tracing::debug!(%plugin, "{message}"),
        2 => tracing::info!(%plugin, "{message}"),
        3 => tracing::warn!(%plugin, "{message}"),
        _ => tracing::error!(%plugin, "{message}"),
    }
}

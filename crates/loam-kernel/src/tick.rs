//! One tick: drain the edge queues, call each plugin once, apply the
//! writes and commands, answer the edge.

use std::collections::BTreeMap;
use std::sync::Arc;

use loam_contracts::Registry;
use loam_model::{EdgeEvents, StatusDecision, StatusEvent, StatusRequest};
use loam_plugin::{PluginId, Resolved};
use uuid::Uuid;

use crate::handles::SharedHandles;
use crate::kernel::{KernelConfig, KernelStats};
use crate::plugin::{Command, PluginFault, TickInput, TickOutput};
use crate::slot::PluginSlot;
use crate::status::{Declared, merge};
use crate::store::{EntityId, Store};
use crate::writes::{self, Checked};

/// The status ping event.
pub const PING: &str = "loam:status/ping";

/// Everything the tick loop owns.
pub(crate) struct State {
    pub store: Store,
    pub handles: SharedHandles,
    pub events: EdgeEvents,
    pub slots: Vec<PluginSlot>,
    pub graph: Resolved,
    pub registry: Arc<Registry>,
    pub players: BTreeMap<Uuid, EntityId>,
    pub tick: u64,
    pub cfg: KernelConfig,
    pub stats: Arc<KernelStats>,
}

impl State {
    pub(crate) fn run_tick(&mut self) {
        self.tick += 1;
        self.stats.set_tick(self.tick);
        self.apply_presence();
        let pings = self.events.drain_status(self.cfg.status_batch);
        let requests: Vec<StatusRequest> = pings.iter().map(|p| p.request.clone()).collect();
        let mut decisions = vec![StatusDecision::default(); requests.len()];
        let mut writes: BTreeMap<PluginId, Vec<Checked>> = BTreeMap::new();
        for i in 0..self.slots.len() {
            if let Some(out) = self.call(i, &requests) {
                self.accept(i, out, &mut decisions, &mut writes);
            }
        }
        self.settle_traps();
        writes::apply(&mut self.store, &writes);
        answer(pings, decisions);
    }

    /// Calls one plugin if it has a query or a batch to handle.
    fn call(&mut self, i: usize, requests: &[StatusRequest]) -> Option<TickOutput> {
        let slot = self.slots.get_mut(i)?;
        let wants_ping = slot.subscribes(PING) && !requests.is_empty();
        if !slot.on || (slot.manifest.queries.is_empty() && !wants_ping) {
            return None;
        }
        let input = TickInput {
            tick: self.tick,
            queries: slot
                .state
                .pack(&self.store, &self.handles, &slot.manifest.queries),
            pings: if wants_ping {
                requests.to_vec()
            } else {
                Vec::new()
            },
        };
        match slot.instance.tick(&input) {
            Ok(out) => Some(out),
            Err(PluginFault::Trap(why)) => {
                tracing::warn!(plugin = %slot.manifest.id, "trapped: {why}");
                None
            }
            Err(PluginFault::Failed(why)) => {
                tracing::warn!(plugin = %slot.manifest.id, "returned an error: {why}");
                None
            }
        }
    }

    fn accept(
        &mut self,
        i: usize,
        out: TickOutput,
        decisions: &mut [StatusDecision],
        writes: &mut BTreeMap<PluginId, Vec<Checked>>,
    ) {
        let Some(slot) = self.slots.get(i) else {
            return;
        };
        let id = slot.manifest.id.clone();
        if !out.decisions.is_empty() {
            if out.decisions.len() == decisions.len() {
                let declared = slot.declared(PING);
                for (into, from) in decisions.iter_mut().zip(out.decisions) {
                    merge(into, from, &Declared(&declared), &id);
                }
            } else {
                tracing::warn!(plugin = %id, "returned {} decisions for {} pings; ignored", out.decisions.len(), decisions.len());
            }
        }
        let rows: BTreeMap<String, &[EntityId]> = slot
            .manifest
            .queries
            .keys()
            .map(|q| (q.clone(), slot.state.rows(q)))
            .collect();
        let checked = writes::check(&slot.manifest, &self.store, &rows, out.writes);
        writes.insert(id.clone(), checked);
        run_commands(&id, out.commands);
    }

    /// Counts traps, and turns a plugin off after too many.
    fn settle_traps(&mut self) {
        let limit = self.cfg.traps_before_disable;
        let mut off = Vec::new();
        for slot in self.slots.iter_mut().filter(|s| s.on) {
            let n = slot.instance.take_traps();
            if n > 0 {
                slot.traps = slot.traps.saturating_add(n);
                slot.state.reset();
                tracing::warn!(plugin = %slot.manifest.id, traps = slot.traps, limit, "the plugin trapped; a new copy runs it");
                if slot.traps >= limit {
                    off.push(slot.manifest.id.clone());
                }
            }
        }
        for id in off {
            self.disable(&id);
        }
    }

    /// Turns a plugin off, and every plugin that cannot run without it.
    fn disable(&mut self, id: &PluginId) {
        for gone in self.graph.disabling(id) {
            let Some(slot) = self
                .slots
                .iter_mut()
                .find(|s| s.manifest.id == gone && s.on)
            else {
                continue;
            };
            slot.on = false;
            slot.instance.disabled();
            self.registry.remove_plugin(gone.as_str());
            let why = if &gone == id {
                format!(
                    "{} traps, the limit is {}",
                    slot.traps, self.cfg.traps_before_disable
                )
            } else {
                format!("it needs {id}, which was disabled")
            };
            tracing::error!(target: "loam::alert", plugin = %gone, "plugin disabled: {why}");
            self.stats.disabled(gone.to_string(), why);
        }
    }
}

fn run_commands(plugin: &PluginId, commands: Vec<Command>) {
    for c in commands {
        match c {
            Command::Log { level, message } => match level {
                0 => tracing::trace!(%plugin, "{message}"),
                1 => tracing::debug!(%plugin, "{message}"),
                2 => tracing::info!(%plugin, "{message}"),
                3 => tracing::warn!(%plugin, "{message}"),
                _ => tracing::error!(%plugin, "{message}"),
            },
            // ponytail: no event may be raised by a plugin in 0.0.2; the 0.0.4 pipeline queues them.
            Command::Raise { event, .. } => {
                tracing::warn!(%plugin, event, "raise ignored: plugins cannot raise events yet");
            }
        }
    }
}

fn answer(pings: Vec<StatusEvent>, decisions: Vec<StatusDecision>) {
    for (ping, decision) in pings.into_iter().zip(decisions) {
        // The edge may have stopped waiting; that is not an error.
        let _ = ping.reply.send(decision);
    }
}

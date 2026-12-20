//! One tick: drain the edge queues, call each plugin once, apply the
//! writes and commands, answer the edge.

use std::collections::BTreeMap;
use std::sync::Arc;

use loam_contracts::Registry;
use loam_model::{EdgeEvents, PlayerCommand, StatusDecision, StatusEvent, StatusRequest};
use loam_plugin::{PluginId, Resolved, WorldSelect};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::handles::SharedHandles;
use crate::kernel::{KernelConfig, KernelStats};
use crate::plugin::{BusMessage, Command, PluginFault, TickInput, TickOutput, WorldEvent};
use crate::slot::PluginSlot;
use crate::status::{Declared, merge};
use crate::store::{EntityId, Store};
use crate::world_plugin::WorldPlugin;
use crate::worlds::Worlds;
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
    pub clients: BTreeMap<EntityId, mpsc::Sender<PlayerCommand>>,
    pub worlds: Arc<Worlds>,
    /// The partition: the world of each player entity.
    pub members: BTreeMap<EntityId, String>,
    pub world_plugins: Vec<WorldPlugin>,
    pub pending_events: Vec<WorldEvent>,
    pub inboxes: BTreeMap<(String, String), Vec<BusMessage>>,
    pub trap_totals: BTreeMap<PluginId, u32>,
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
        let events = std::mem::take(&mut self.pending_events);
        let mut writes: Vec<Vec<Checked>> = Vec::new();
        for i in 0..self.slots.len() {
            if let Some(out) = self.call(i, &requests, &events) {
                self.accept(i, out, &mut decisions, &mut writes);
            }
        }
        self.settle_traps();
        writes::apply(&mut self.store, &writes);
        self.apply_requests();
        answer(pings, decisions);
    }

    /// Calls one plugin if it has a query or a batch to handle.
    fn call(
        &mut self,
        i: usize,
        requests: &[StatusRequest],
        events: &[WorldEvent],
    ) -> Option<TickOutput> {
        let slot = self.slots.get_mut(i)?;
        if !slot.on {
            return None;
        }
        let wants_ping = slot.world.is_none() && slot.subscribes(PING) && !requests.is_empty();
        let seen: Vec<WorldEvent> = events
            .iter()
            .filter(|e| slot.subscribes(e.event) && slot.sees(&e.world))
            .cloned()
            .collect();
        let messages = slot
            .world
            .clone()
            .and_then(|w| self.inboxes.remove(&(slot.manifest.id.to_string(), w)));
        let messages = messages.unwrap_or_default();
        if slot.manifest.queries.is_empty() && !wants_ping && seen.is_empty() && messages.is_empty()
        {
            return None;
        }
        let members = &self.members;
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
        let input = TickInput {
            tick: self.tick,
            queries,
            pings: if wants_ping {
                requests.to_vec()
            } else {
                Vec::new()
            },
            events: seen,
            messages,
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
        writes: &mut Vec<Vec<Checked>>,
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
        let checked = writes::check(
            &slot.manifest,
            slot.world.as_deref(),
            &self.store,
            &rows,
            out.writes,
        );
        writes.push(checked);
        run_commands(&id, out.commands);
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

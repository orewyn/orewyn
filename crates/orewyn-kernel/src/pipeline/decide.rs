//! Deciding: read-only calls with the batch, one call for each subscribed copy.

use crate::kernel::slot::port::PluginCall;
use orewyn_contracts::logs::{self, Quote};
use std::collections::BTreeMap;

use orewyn_contracts::{DecisionKind, EventDef, EventSub, PluginId};

use super::jobs::Job;
use crate::kernel::events::Origin;
use crate::kernel::events::chain::{Decide, Fault, FaultKind};
use crate::kernel::events::ingest;
use crate::kernel::events::resolve::Decided;
use crate::kernel::events::state::Core;
use crate::kernel::events::wire::{Batch, Item};
use crate::kernel::plugin::{Command, TickOutput};
use crate::kernel::tick::State;
use crate::model::item::ItemData;

pub(crate) fn item(c: &Core) -> Item {
    Item {
        id: c.id,
        world: c.world.clone(),
        body: c.body.clone(),
    }
}

impl State {
    pub(crate) fn decide(&mut self, number: usize, def: &EventDef, items: &[&Core]) -> Decide {
        let mut out = Decide {
            per_item: vec![Vec::new(); items.len()],
            faults: Vec::new(),
        };
        // What each calling slot gets: its batch, and what to do with its answer.
        let mut plans: BTreeMap<usize, Plan> = BTreeMap::new();
        let mut jobs = Vec::new();
        // A line of the console needs no answer: it is how an admin mends what is broken.
        let typed: Vec<usize> = (0..items.len())
            .filter(|k| !items.get(*k).is_some_and(|c| c.body.is_console()))
            .collect();
        for &i in self.routes.decides(number) {
            let Some(slot) = self.slots.get(i).filter(|s| !s.pause.is_paused()) else {
                continue;
            };
            let seen: Vec<usize> = items.iter().enumerate().map(|(k, _)| k).collect();
            if seen.is_empty() {
                continue;
            }
            let declared = slot.declared_kinds(def);
            let sub = slot.manifest.events.get(&def.id);
            let batch = Batch {
                event: def.id.clone(),
                items: seen
                    .iter()
                    .filter_map(|k| items.get(*k))
                    .map(|c| item(c))
                    .collect(),
            };
            plans.insert(
                i,
                Plan {
                    origin: self.origin(slot),
                    fields: declared.keys().cloned().collect(),
                    declared,
                    seen,
                    plugin: slot.manifest.id.clone(),
                    needed: if sub.is_some_and(EventSub::needs_answer) {
                        typed.clone()
                    } else {
                        Vec::new()
                    },
                },
            );
            jobs.push(Job {
                slot: i,
                kind: PluginCall::Tick,
                fill: Box::new(move |input| input.decide = vec![batch]),
            });
        }
        let item_data = self.worlds.item_data().unwrap_or_default();
        for (i, result) in self.run_jobs(jobs) {
            let Some(plan) = plans.remove(&i) else {
                continue;
            };
            match result {
                Err(_) => {
                    let all = plan.seen.clone();
                    out.faults.push(plan.fault(FaultKind::TimedOut, all));
                }
                Ok(o) => {
                    if o.overran {
                        let all = plan.seen.clone();
                        out.faults.push(plan.fault(FaultKind::Overran, all));
                    }
                    let mut sink = Sink {
                        items: &item_data,
                        def,
                        declared: &plan.declared,
                        origin: &plan.origin,
                        seen: &plan.seen,
                        plugin: &plan.plugin,
                    };
                    let unusable = sink.take(o, &mut out);
                    // Only a needed answer is missed: for the others a decision that does
                    // not count is no decision.
                    if !plan.needed.is_empty() && !unusable.is_empty() {
                        out.faults.push(plan.fault(FaultKind::Unusable, unusable));
                    }
                }
            }
        }
        self.alert_unanswered(def, &out.faults);
        out
    }
}

/// What the kernel keeps of a decide call until the answer comes back.
struct Plan {
    origin: Origin,
    fields: Vec<String>,
    declared: BTreeMap<String, Vec<DecisionKind>>,
    seen: Vec<usize>,
    plugin: PluginId,
    /// The items that need the answer of this plugin.
    needed: Vec<usize>,
}

impl Plan {
    fn fault(&self, kind: FaultKind, items: Vec<usize>) -> Fault {
        Fault {
            origin: self.origin.clone(),
            kind,
            fields: self.fields.clone(),
            needed: self
                .needed
                .iter()
                .copied()
                .filter(|k| items.contains(k))
                .collect(),
            items,
        }
    }
}

/// Where the decisions of one plugin go: the event, the kinds it declared and the items it saw.
struct Sink<'a> {
    items: &'a ItemData,
    def: &'a EventDef,
    declared: &'a BTreeMap<String, Vec<DecisionKind>>,
    origin: &'a Origin,
    seen: &'a [usize],
    plugin: &'a PluginId,
}

impl Sink<'_> {
    /// Says how many writes and events of the call were left out.
    fn tell_dropped(&self, dropped: usize) {
        if dropped > 0 && logs::admits(self.plugin, Quote::Refusal) {
            tracing::error!(
                plugin.id = %self.plugin,
                plugin.event.id = %self.def.id,
                minecraft.operation.dropped = dropped,
                "writes or events from a decide call were dropped: Decide is read-only"
            );
        }
    }

    /// Says why a decision was dropped.
    fn tell_refused(&self, why: &dyn std::fmt::Display) {
        if let Some(why) = logs::quote(self.plugin, Quote::Refusal, why) {
            tracing::warn!(
                plugin.id = %self.plugin,
                plugin.event.id = %self.def.id,
                exception.message = %why,
                "a decision was dropped"
            );
        }
    }

    /// Takes the decisions that count, and gives the items that have no answer or one of which
    /// a decision was dropped.
    fn take(&mut self, o: TickOutput, out: &mut Decide) -> Vec<usize> {
        let (def, plugin) = (self.def, self.plugin);
        let mut dropped = o.writes.len();
        for c in &o.commands {
            match c {
                Command::Log { level, message } => logs::line(plugin, *level, message),
                Command::Raise { .. } => dropped += 1,
            }
        }
        self.tell_dropped(dropped);
        let Some(batch) = o.decided.into_iter().find(|b| b.event == def.id) else {
            return self.seen.to_vec();
        };
        if batch.items.len() != self.seen.len() {
            if logs::admits(plugin, Quote::Refusal) {
                tracing::warn!(
                    plugin.id = %plugin,
                    "returned {} decision lists for {} events; ignored",
                    batch.items.len(),
                    self.seen.len()
                );
            }
            return self.seen.to_vec();
        }
        let unread = batch.unread.iter().filter_map(|at| self.seen.get(*at));
        let mut unusable: Vec<usize> = unread.copied().collect();
        for (k, list) in self.seen.iter().zip(batch.items) {
            for d in list {
                match ingest::check(def, self.declared, d, &|id| {
                    self.items.table.get(id).is_some()
                }) {
                    Ok(decision) => {
                        if let Some(v) = out.per_item.get_mut(*k) {
                            v.push(Decided {
                                origin: self.origin.clone(),
                                decision,
                            });
                        }
                    }
                    Err(why) => {
                        self.tell_refused(&why);
                        unusable.push(*k);
                    }
                }
            }
        }
        unusable
    }
}

//! Deciding: read-only calls with the batch, one call for each subscribed copy.

use std::collections::BTreeMap;

use crate::plugin::{DecisionKind, EventDef, PluginId};

use super::jobs::Job;
use crate::kernel::events::Origin;
use crate::kernel::events::chain::{Decide, Fault, FaultKind};
use crate::kernel::events::ingest;
use crate::kernel::events::resolve::Decided;
use crate::kernel::events::state::Core;
use crate::kernel::events::wire::{Batch, Item};
use crate::kernel::plugin::{Command, PluginFault, TickOutput};
use crate::kernel::tick::State;
use crate::model::item::ItemData;
use crate::plugin::logs;

pub(crate) fn item(c: &Core) -> Item {
    Item {
        id: c.id,
        world: c.world.clone(),
        body: c.body.clone(),
    }
}

impl State {
    pub(crate) fn decide(&mut self, def: &EventDef, items: &[&Core]) -> Decide {
        let mut out = Decide {
            per_item: vec![Vec::new(); items.len()],
            faults: Vec::new(),
        };
        // What each calling slot gets: its batch, and what to do with its answer.
        let mut plans: BTreeMap<usize, Plan> = BTreeMap::new();
        let mut jobs = Vec::new();
        for (i, slot) in self.slots.iter().enumerate() {
            if !slot.on || !slot.decides(def) {
                continue;
            }
            let seen: Vec<usize> = items
                .iter()
                .enumerate()
                .filter(|(_, c)| slot.sees_event(def, c))
                .map(|(k, _)| k)
                .collect();
            if seen.is_empty() {
                continue;
            }
            let declared = slot.declared_kinds(def);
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
                },
            );
            jobs.push(Job {
                slot: i,
                fill: Box::new(move |input| input.decide = vec![batch]),
            });
        }
        let item_data = self.worlds.item_data().unwrap_or_default();
        for (i, result) in self.run_jobs(jobs) {
            let Some(plan) = plans.remove(&i) else {
                continue;
            };
            let fault = |kind| Fault {
                origin: plan.origin.clone(),
                kind,
                fields: plan.fields.clone(),
                items: plan.seen.clone(),
            };
            match result {
                Err(PluginFault::Trap(_) | PluginFault::Failed(_)) => {
                    out.faults.push(fault(FaultKind::TimedOut));
                }
                Ok(o) => {
                    if o.overran {
                        out.faults.push(fault(FaultKind::Overran));
                    }
                    let mut sink = Sink {
                        items: &item_data,
                        def,
                        declared: &plan.declared,
                        origin: &plan.origin,
                        seen: &plan.seen,
                        plugin: &plan.plugin,
                    };
                    sink.take(o, &mut out);
                }
            }
        }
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
    fn take(&mut self, o: TickOutput, out: &mut Decide) {
        let (def, plugin) = (self.def, self.plugin);
        let mut dropped = o.writes.len();
        for c in &o.commands {
            match c {
                Command::Log { level, message } => logs::line(plugin, *level, message),
                Command::Raise { .. } => dropped += 1,
            }
        }
        if dropped > 0 {
            tracing::error!(
                plugin.id = %plugin,
                plugin.event.id = %def.id,
                minecraft.operation.dropped = dropped,
                "writes or events from a decide call were dropped: Decide is read-only"
            );
        }
        let Some(batch) = o.decided.into_iter().find(|b| b.event == def.id) else {
            return;
        };
        if batch.items.len() != self.seen.len() {
            tracing::warn!(
                plugin.id = %plugin,
                "returned {} decision lists for {} events; ignored",
                batch.items.len(),
                self.seen.len()
            );
            return;
        }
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
                        tracing::warn!(
                            plugin.id = %plugin,
                            plugin.event.id = %def.id,
                            exception.message = %why,
                            "a decision was dropped"
                        );
                    }
                }
            }
        }
    }
}

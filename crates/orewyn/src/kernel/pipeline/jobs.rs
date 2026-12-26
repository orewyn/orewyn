//! Running plugin calls: the lanes that keep contract calls deterministic,
//! the pool that runs the lanes, and the order in which results come back
//! ([ADR 0066](../../../../docs/adr/0066-the-pool-crate.md),
//! [ADR 0068](../../../../docs/adr/0068-queued-calls-run-in-the-documented-order.md)).
//!
//! A phase is a list of jobs, one for each plugin copy that has work. The
//! jobs split into lanes. Jobs in one lane run one after another, in a fixed
//! order, on one thread; different lanes run in parallel. Two copies that
//! can call each other are always in one lane, so no copy is ever called
//! while another thread runs it, and the result of a phase is the same on
//! any number of workers.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use crate::kernel::entities::Entity;
use crate::plugin::PluginId;

use crate::kernel::plugin::{PluginFault, TickInput, TickOutput};
use crate::kernel::slot::PluginSlot;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What a job adds to the input of its call.
pub(crate) type Fill = Box<dyn FnOnce(&mut TickInput) + Send>;

/// One call of one plugin copy.
pub(crate) struct Job {
    /// The slot to call.
    pub slot: usize,
    /// Adds the batch, the events or the messages to the input.
    pub fill: Fill,
}

/// The result of a job, with the slot it belongs to.
pub(crate) type Done = (usize, Result<TickOutput, PluginFault>);

struct LaneJob<'a> {
    slot: &'a mut PluginSlot,
    index: usize,
    order: (String, u64, PluginId),
    fill: Option<Fill>,
}

struct Lane<'a> {
    jobs: Vec<LaneJob<'a>>,
}

/// A lane: stage, plugin component, and the region that the lane serves.
type LaneKey = (u8, usize, Option<(String, u64)>);

impl State {
    /// Runs the jobs of one phase and returns the results in slot order.
    pub(crate) fn run_jobs(&mut self, jobs: Vec<Job>) -> Vec<Done> {
        if jobs.is_empty() {
            return Vec::new();
        }
        // Only the lane of a region copy depends on them, and finding them visits every copy.
        let regional = |job: &Job| self.slots.get(job.slot).is_some_and(|s| s.region.is_some());
        let impure = if jobs.iter().any(regional) {
            self.impure_components()
        } else {
            BTreeSet::new()
        };
        let mut lanes = lanes(&mut self.slots, &self.components, &impure, jobs);
        let mut done = Vec::new();
        // Instance and world copies first, then region copies.
        for stage in [0u8, 1] {
            let keys: Vec<LaneKey> = lanes.keys().filter(|k| k.0 == stage).cloned().collect();
            let mut units: Vec<Lane<'_>> = Vec::new();
            for k in keys {
                if let Some(mut jobs) = lanes.remove(&k) {
                    // Instance lanes run in slot order, which is plugin-ID order.
                    if stage == 1 {
                        jobs.sort_by(|a, b| a.order.cmp(&b.order));
                    }
                    units.push(Lane { jobs });
                }
            }
            let view = View {
                store: &self.store,
                handles: &self.handles,
                members: &self.members,
                parts: &self.parts,
                entities: &self.entities,
                tick: self.tick,
            };
            // The workers of the pool do not know the span that waits for them.
            let phase = tracing::Span::current();
            let results = self.pool.map_paced(&mut self.pace, &mut units, |lane| {
                lane.jobs
                    .iter_mut()
                    .map(|job| {
                        let id = job.slot.id();
                        let call =
                            tracing::info_span!(parent: &phase, "plugin.call", plugin.id = %id);
                        let _in = call.enter();
                        let started = crate::kernel::replay::clock::now();
                        (view.run(job), started.elapsed())
                    })
                    .collect::<Vec<(Done, Duration)>>()
            });
            done.extend(results.into_iter().flatten());
        }
        done.sort_by_key(|((i, _), _)| *i);
        for ((i, _), took) in &done {
            if let Some(slot) = self.slots.get(*i) {
                self.stats.add_plugin_time(slot.id().as_str(), *took);
                if let Some(profiler) = &mut self.diagnostics.profiler {
                    profiler.record(slot.id(), *took);
                }
            }
        }
        done.into_iter().map(|(result, _)| result).collect()
    }
}

/// Sorts the jobs into lanes.
fn lanes<'a>(
    slots: &'a mut [PluginSlot],
    components: &BTreeMap<PluginId, usize>,
    impure: &BTreeSet<usize>,
    jobs: Vec<Job>,
) -> BTreeMap<LaneKey, Vec<LaneJob<'a>>> {
    let by_slot: BTreeMap<usize, Fill> = jobs.into_iter().map(|j| (j.slot, j.fill)).collect();
    let mut lanes: BTreeMap<LaneKey, Vec<LaneJob<'_>>> = BTreeMap::new();
    // Steps from job to job, so that a copy without one costs nothing.
    let mut rest = slots.iter_mut();
    let mut next = 0;
    for (index, fill) in by_slot {
        let Some(slot) = rest.nth(index - next) else {
            break;
        };
        next = index + 1;
        let component = components.get(slot.id()).copied().unwrap_or(usize::MAX);
        let world = slot.world.clone().unwrap_or_default();
        let region = slot.region.map_or(0, |r| r.0);
        let key = match slot.region {
            None => (0, component, None),
            Some(_) if impure.contains(&component) => (1, component, None),
            Some(_) => (1, component, Some((world.clone(), region))),
        };
        let order = (world, region, slot.id().clone());
        lanes.entry(key).or_default().push(LaneJob {
            slot,
            index,
            order,
            fill: Some(fill),
        });
    }
    lanes
}

/// What a job reads while it runs: the store and the maps, not writable.
struct View<'a> {
    store: &'a crate::kernel::store::Store,
    handles: &'a crate::kernel::handles::SharedHandles,
    members: &'a BTreeMap<EntityId, String>,
    parts: &'a crate::kernel::partition::Partitions,
    entities: &'a crate::kernel::entities::Entities,
    tick: u64,
}

impl View<'_> {
    /// Whether the copy of a world and region sees an entity in its queries.
    fn sees(
        &self,
        entity: EntityId,
        world: Option<&str>,
        region: Option<crate::model::RegionKey>,
        select: &crate::plugin::WorldSelect,
    ) -> bool {
        let player = self.members.get(&entity);
        let other = self.entities.all.get(&entity);
        let Some(w) = player.or_else(|| other.map(Entity::world)) else {
            return world.is_none() && matches!(select, crate::plugin::WorldSelect::All);
        };
        let Some(own) = world else {
            return select.selects(w);
        };
        let region_of = || match other {
            Some(o) => {
                #[allow(clippy::cast_possible_truncation, reason = "a position is in range")]
                let [x, z] = [o.position[0], o.position[2]].map(|v| v.floor() as i32);
                self.parts.region_at(w, x, z)
            }
            None => self
                .parts
                .region_of(entity)
                .filter(|(pw, _)| pw == w)
                .map(|(_, k)| *k),
        };
        own == w && region.is_none_or(|r| region_of() == Some(r))
    }

    /// Packs the batch of a copy, fills the input and runs the call.
    fn run(&self, job: &mut LaneJob<'_>) -> Done {
        let slot = &mut *job.slot;
        let (world, region, select) = (slot.world.clone(), slot.region, slot.select.clone());
        let visible = |e: EntityId| self.sees(e, world.as_deref(), region, &select);
        let queries = slot
            .state
            .pack(self.store, self.handles, &slot.manifest.queries, &visible);
        let mut input = TickInput {
            tick: self.tick,
            queries,
            ..TickInput::default()
        };
        if let Some(fill) = job.fill.take() {
            fill(&mut input);
        }
        let r = slot.instance.tick(input);
        log_fault(slot, &r);
        (job.index, r)
    }
}

fn log_fault(slot: &PluginSlot, r: &Result<TickOutput, PluginFault>) {
    match r {
        Err(PluginFault::Trap(why)) => {
            tracing::warn!(
                plugin.id = %slot.manifest.id,
                exception.message = %why,
                "trapped"
            );
        }
        Err(PluginFault::Failed(why)) => {
            tracing::warn!(
                plugin.id = %slot.manifest.id,
                exception.message = %why,
                "returned an error"
            );
        }
        Ok(_) => {}
    }
}

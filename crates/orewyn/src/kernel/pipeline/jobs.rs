//! Running plugin calls: the lanes that keep contract calls deterministic,
//! the pool that runs the lanes, and the order in which results come back
//! ([ADR 0066](../../../../docs/adr/0066-the-pool-crate.md)).
//!
//! A phase is a list of jobs, one for each plugin that has work. The jobs split into
//! lanes, one for each group of plugins that can call each other. Jobs in one lane run
//! one after another, in plugin-ID order, on one thread; different lanes run in parallel.
//! So no plugin is ever called while another thread runs it, and the result of a phase is
//! the same on any number of workers.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::kernel::entities::Entity;
use crate::plugin::PluginId;

use crate::kernel::plugin::{PluginFault, TickInput, TickOutput};
use crate::kernel::slot::PluginSlot;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What a job adds to the input of its call.
pub(crate) type Fill = Box<dyn FnOnce(&mut TickInput) + Send>;

/// One call of one plugin.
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
    fill: Option<Fill>,
}

struct Lane<'a> {
    jobs: Vec<LaneJob<'a>>,
}

impl State {
    /// Runs the jobs of one phase and returns the results in slot order.
    pub(crate) fn run_jobs(&mut self, jobs: Vec<Job>) -> Vec<Done> {
        // Plugins run inside the tick, so what they read is the state of this phase.
        self.worlds.publish_view();
        if jobs.is_empty() {
            return Vec::new();
        }
        let mut units: Vec<Lane<'_>> = lanes(&mut self.slots, &self.components, jobs)
            .into_values()
            .map(|jobs| Lane { jobs })
            .collect();
        let view = View {
            store: &self.store,
            handles: &self.handles,
            members: &self.members,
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
                    let call = tracing::info_span!(parent: &phase, "plugin.call", plugin.id = %id);
                    let _in = call.enter();
                    let started = crate::kernel::replay::clock::now();
                    (view.run(job), started.elapsed())
                })
                .collect::<Vec<(Done, Duration)>>()
        });
        let mut done: Vec<_> = results.into_iter().flatten().collect();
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
    jobs: Vec<Job>,
) -> BTreeMap<usize, Vec<LaneJob<'a>>> {
    let by_slot: BTreeMap<usize, Fill> = jobs.into_iter().map(|j| (j.slot, j.fill)).collect();
    let mut lanes: BTreeMap<usize, Vec<LaneJob<'_>>> = BTreeMap::new();
    // Steps from job to job, so that a plugin without one costs nothing.
    let mut rest = slots.iter_mut();
    let mut next = 0;
    for (index, fill) in by_slot {
        let Some(slot) = rest.nth(index - next) else {
            break;
        };
        next = index + 1;
        let component = components.get(slot.id()).copied().unwrap_or(usize::MAX);
        lanes.entry(component).or_default().push(LaneJob {
            slot,
            index,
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
    entities: &'a crate::kernel::entities::Entities,
    tick: u64,
}

impl View<'_> {
    /// Whether a plugin enabled in the selected worlds sees an entity in its queries.
    fn sees(&self, entity: EntityId, select: &crate::plugin::WorldSelect) -> bool {
        let player = self.members.get(&entity);
        let other = self.entities.all.get(&entity);
        player.or_else(|| other.map(Entity::world)).map_or_else(
            || matches!(select, crate::plugin::WorldSelect::All),
            |w| select.selects(w),
        )
    }

    /// Packs the batch of a plugin, fills the input and runs the call.
    fn run(&self, job: &mut LaneJob<'_>) -> Done {
        let slot = &mut *job.slot;
        let select = slot.select.clone();
        let visible = |e: EntityId| self.sees(e, &select);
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

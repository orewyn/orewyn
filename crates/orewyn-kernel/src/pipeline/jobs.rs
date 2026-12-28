//! Running plugin calls: the lanes that keep contract calls deterministic,
//! the pool that runs the lanes, and the order in which results come back
//! ([ADR-0057](../../../../docs/adr/ADR-0057-the-pool-crate.md)).
//!
//! A phase is a list of jobs, one for each plugin that has work. The jobs split into
//! lanes, one for each group of plugins that can call each other. Jobs in one lane run
//! one after another, in plugin-ID order, on one thread; different lanes run in parallel.
//! So no plugin is ever called while another thread runs it, and the result of a phase is
//! the same on any number of workers.

use orewyn_contracts::logs::{self, Quote};
use std::collections::BTreeMap;
use std::time::Duration;

use crate::kernel::plugin::{PluginFault, TickInput, TickOutput};
use crate::kernel::routes::Routes;
use crate::kernel::slot::PluginSlot;
use crate::kernel::slot::port::PluginCall;
use crate::kernel::tick::State;

/// What a job adds to the input of its call.
pub(crate) type Fill = Box<dyn FnOnce(&mut TickInput) + Send>;

/// Makes the call of a job from its input.
pub(crate) type Kind = fn(Box<TickInput>) -> PluginCall;

/// One call of one plugin.
pub(crate) struct Job {
    /// The slot to call.
    pub slot: usize,
    /// What sort of call it is.
    pub kind: Kind,
    /// Adds the batch, the events or the messages to the input.
    pub fill: Fill,
}

/// The result of a job, with the slot it belongs to.
pub(crate) type Done = (usize, Result<TickOutput, PluginFault>);

struct LaneJob<'a> {
    slot: &'a mut PluginSlot,
    index: usize,
    kind: Kind,
    fill: Option<Fill>,
}

struct Lane<'a> {
    jobs: Vec<LaneJob<'a>>,
}

impl State {
    /// Runs the jobs of one phase and returns the results in slot order.
    pub(crate) fn run_jobs(&mut self, jobs: Vec<Job>) -> Vec<Done> {
        // Plugins run inside the tick, so what they read is the state of this phase.
        let queries = |j: &Job| {
            let slot = self.slots.get(j.slot);
            slot.is_some_and(|s| !s.manifest.queries.is_empty())
        };
        // Only a call with queries packs rows. The end of the tick publishes for the rest.
        if jobs.iter().any(queries) {
            self.publish_components();
        }
        self.worlds.publish_view();
        if jobs.is_empty() {
            return Vec::new();
        }
        let mut units: Vec<Lane<'_>> = lanes(&mut self.slots, &self.routes, jobs)
            .into_values()
            .map(|jobs| Lane { jobs })
            .collect();
        let components = self.worlds.latest_view().component_view();
        let view = View {
            components: &components,
            handles: &self.handles,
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
    routes: &Routes,
    jobs: Vec<Job>,
) -> BTreeMap<usize, Vec<LaneJob<'a>>> {
    let by_slot: BTreeMap<usize, (Kind, Fill)> = jobs
        .into_iter()
        .map(|j| (j.slot, (j.kind, j.fill)))
        .collect();
    let mut lanes: BTreeMap<usize, Vec<LaneJob<'_>>> = BTreeMap::new();
    // Steps from job to job, so that a plugin without one costs nothing.
    let mut rest = slots.iter_mut();
    let mut next = 0;
    for (index, (kind, fill)) in by_slot {
        let Some(slot) = rest.nth(index - next) else {
            break;
        };
        next = index + 1;
        lanes.entry(routes.lane(index)).or_default().push(LaneJob {
            slot,
            index,
            kind,
            fill: Some(fill),
        });
    }
    lanes
}

/// What a job reads while it runs: the published components and the handles.
struct View<'a> {
    components: &'a crate::kernel::store::ComponentView,
    handles: &'a crate::kernel::handles::SharedHandles,
    tick: u64,
}

impl View<'_> {
    /// Packs the batch of a plugin, fills the input and runs the call.
    fn run(&self, job: &mut LaneJob<'_>) -> Done {
        let slot = &mut *job.slot;
        let queries = slot.state.pack(self.components, self.handles);
        let mut input = TickInput {
            tick: self.tick,
            queries,
            ..TickInput::default()
        };
        if let Some(fill) = job.fill.take() {
            fill(&mut input);
        }
        let r = slot.call((job.kind)(Box::new(input)));
        log_fault(slot, &r);
        (job.index, r)
    }
}

fn log_fault(slot: &PluginSlot, r: &Result<TickOutput, PluginFault>) {
    let (trapped, why) = match r {
        Err(PluginFault::Trap(why)) => (true, why),
        Err(PluginFault::Failed(why)) => (false, why),
        Ok(_) => return,
    };
    let id = &slot.manifest.id;
    let Some(why) = logs::quote(id, Quote::Fault, why) else {
        return;
    };
    if trapped {
        tracing::warn!(plugin.id = %id, exception.message = %why, "trapped");
    } else {
        tracing::warn!(plugin.id = %id, exception.message = %why, "returned an error");
    }
}

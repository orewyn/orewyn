//! Running plugin calls: each goes into the inbox of its plugin's lane, the threads of the
//! plugins run the lanes, and the tick takes the answers in the order of the schedule
//! ([ADR-0790](../../../../docs/adr/ADR-0790-plugins-run-on-threads-with-inboxes.md)).
//!
//! A phase is a list of jobs, one for each plugin that has work. The plugins that can call
//! each other share a lane, and its calls run one after another, in the order in which they
//! were posted, so no plugin is ever called while another thread runs it. Different lanes run
//! in parallel. A thread packs the query rows of a call when the call starts, from the view
//! that the phase published.

use orewyn_contracts::logs::{self, Quote};
use orewyn_model::clock::{Clock as _, SystemClock};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use crate::kernel::handles::SharedHandles;
use crate::kernel::plugin::{PluginFault, TickInput, TickOutput};
use crate::kernel::slot::deliver::deliver;
use crate::kernel::slot::lane::Posted;
use crate::kernel::slot::port::{PluginAnswer, PluginCall};
use crate::kernel::slot::seat::Seat;
use crate::kernel::store::ComponentView;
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

/// What a thread gives back for one call: the answer and the time that the plugin took.
type Answered = (Result<TickOutput, PluginFault>, Duration);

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
        self.publish_spawned_names();
        self.worlds.publish_view();
        if jobs.is_empty() {
            return Vec::new();
        }
        let packing = Packing {
            components: self.worlds.latest_view().component_view(),
            handles: self.handles.clone(),
            tick: self.tick,
        };
        // Post everything first, so that the lanes run at once.
        let by_slot: BTreeMap<usize, Job> = jobs.into_iter().map(|j| (j.slot, j)).collect();
        let posted: Vec<(usize, Posted<Answered>)> = by_slot
            .into_values()
            .filter_map(|job| self.post_job(job, &packing))
            .collect();
        self.staged.called |= !posted.is_empty();
        for &(i, _) in &posted {
            if let Some(slot) = self.slots.get_mut(i) {
                slot.called = true;
            }
        }
        let mut answers = Vec::with_capacity(posted.len());
        for (i, posted) in posted {
            answers.push((i, self.take_answer(i, posted)));
        }
        answers
    }

    /// Puts one job into the inbox of its plugin.
    fn post_job(&self, job: Job, packing: &Packing) -> Option<(usize, Posted<Answered>)> {
        let slot = self.slots.get(job.slot)?;
        let mut input = TickInput {
            tick: packing.tick,
            ..TickInput::default()
        };
        (job.fill)(&mut input);
        let call = (job.kind)(Box::new(input));
        let limit = slot.limit(self.cfg.call_deadline, call.in_step());
        // The threads of the plugins do not know the span that waits for them.
        let phase = tracing::Span::current();
        let id = slot.id().clone();
        let packing = packing.clone();
        let work = move |seat: &Seat| {
            let _in = tracing::info_span!(parent: &phase, "plugin.call", plugin.id = %id).entered();
            let started = SystemClock.now();
            (packing.run(seat, call), SystemClock.since(started))
        };
        Some((job.slot, slot.post(limit, work)))
    }

    /// Waits for the answer of one job, and counts its time.
    fn take_answer(
        &mut self,
        i: usize,
        posted: Posted<Answered>,
    ) -> Result<TickOutput, PluginFault> {
        let (result, took) = posted.wait().unzip();
        let result = result.unwrap_or(Err(PluginFault::Late));
        let Some(slot) = self.slots.get(i) else {
            return result;
        };
        log_fault(slot.id(), &result);
        if let Some(took) = took {
            self.stats.add_plugin_time(slot.id().as_str(), took);
            if let Some(profiler) = &mut self.diagnostics.profiler {
                profiler.record(slot.id(), took);
            }
        }
        result
    }
}

/// What a thread packs a call's rows from.
#[derive(Clone)]
struct Packing {
    components: Arc<ComponentView>,
    handles: SharedHandles,
    tick: u64,
}

impl Packing {
    /// Packs the rows of the plugin into the call and runs it.
    fn run(&self, seat: &Seat, mut call: PluginCall) -> Result<TickOutput, PluginFault> {
        if let PluginCall::Tick(input) | PluginCall::NestedCommand(input) = &mut call {
            input.queries = seat.state().pack(&self.components, &self.handles);
        }
        let answer = deliver(seat.instance().as_mut(), call);
        match answer {
            PluginAnswer::Tick(result) => result,
            _ => Err(PluginFault::Failed(
                "the plugin gave no answer to the call".to_owned(),
            )),
        }
    }
}

fn log_fault(id: &orewyn_contracts::PluginId, r: &Result<TickOutput, PluginFault>) {
    let (kind, why) = match r {
        Err(PluginFault::Trap(why)) => ("trapped", why.as_str()),
        Err(PluginFault::Failed(why)) => ("returned an error", why.as_str()),
        Err(PluginFault::Late) => ("late", "no answer within the hard deadline"),
        Ok(_) => return,
    };
    let Some(why) = logs::quote(id, Quote::Fault, why) else {
        return;
    };
    match kind {
        "trapped" => tracing::warn!(plugin.id = %id, exception.message = %why, "trapped"),
        "late" => tracing::warn!(
            plugin.id = %id,
            exception.message = %why,
            "the tick stopped waiting for a call"
        ),
        _ => tracing::warn!(plugin.id = %id, exception.message = %why, "returned an error"),
    }
}

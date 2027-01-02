//! The code and the limits of a plugin, which all its copies share.

use orewyn_model::clock::SharedClock;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use wasmtime::Engine;
use wasmtime::component::{Component, InstancePre};

use crate::config::PluginLimits;
use crate::plugin::host::clock::Clock;
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::shared_cache::SharedCache;
use crate::plugin::host::telemetry::PluginTelemetry;
use crate::plugin::host::traps::Traps;

/// What every copy of one plugin ID shares.
pub struct Shared {
    /// The engine.
    pub engine: Engine,
    /// The commit that the instance was built from.
    pub(crate) commit: &'static str,
    /// The compiled package.
    pub component: Component,
    /// The imports, already checked and linked.
    pub pre: InstancePre<Ctx>,
    /// The plugin's manifest.
    pub manifest: Arc<crate::plugin::Manifest>,
    /// Time and memory limits.
    pub limits: PluginLimits,
    /// What the copies record.
    pub telemetry: Arc<PluginTelemetry>,
    /// The clock of the engine.
    pub clock: Arc<Clock>,
    /// The time of the instance.
    pub(crate) time: SharedClock,
    /// The values that the copies share; a reload starts with an empty one.
    pub(crate) cache: Arc<SharedCache>,
    /// Most bytes that one save may return.
    pub state_max: usize,
    /// The traps of the plugin. A job counts its traps here too, and a reload keeps them.
    pub(crate) traps: Arc<Traps>,
    /// Whether the code has a tick system, as `init` says.
    pub(crate) ticks: AtomicBool,
}

impl Shared {
    /// The same code for copies that no tick waits for: with these imports, and the deadline of
    /// a job.
    pub(crate) fn for_job(&self, pre: InstancePre<Ctx>) -> Arc<Self> {
        let mut limits = self.limits;
        limits.soft_deadline = limits.job_deadline;
        limits.hard_deadline = limits.job_deadline;
        limits.hang_deadline = limits.job_deadline;
        Arc::new(Self {
            engine: self.engine.clone(),
            commit: self.commit,
            component: self.component.clone(),
            pre,
            manifest: Arc::clone(&self.manifest),
            limits,
            telemetry: Arc::clone(&self.telemetry),
            clock: Arc::clone(&self.clock),
            time: self.time.clone(),
            cache: Arc::clone(&self.cache),
            state_max: self.state_max,
            traps: Arc::clone(&self.traps),
            ticks: AtomicBool::new(self.ticks.load(Ordering::Relaxed)),
        })
    }
}

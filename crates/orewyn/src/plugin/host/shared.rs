//! The code and the limits of a plugin, which all its copies share.

use std::sync::Arc;

use wasmtime::Engine;
use wasmtime::component::{Component, Linker};

use crate::config::PluginLimits;
use crate::plugin::host::clock::Clock;
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::telemetry::PluginTelemetry;

/// What every copy of one plugin ID shares.
pub struct Shared {
    /// The engine.
    pub engine: Engine,
    /// The compiled package.
    pub component: Component,
    /// The imports, already checked.
    pub linker: Linker<Ctx>,
    /// The plugin's manifest.
    pub manifest: crate::plugin::Manifest,
    /// Time and memory limits.
    pub limits: PluginLimits,
    /// Most calls to another scope in one call.
    pub max_rounds: u32,
    /// What the copies record.
    pub telemetry: Arc<PluginTelemetry>,
    /// The clock of the engine.
    pub clock: Arc<Clock>,
    /// Most bytes that one save may return.
    pub state_max: usize,
}

impl Shared {
    /// The same code for copies that no tick waits for: with these imports, and the deadline of
    /// a job.
    pub(crate) fn for_job(&self, linker: Linker<Ctx>) -> Arc<Self> {
        let mut limits = self.limits;
        limits.soft_deadline = limits.job_deadline;
        limits.hard_deadline = limits.job_deadline;
        Arc::new(Self {
            engine: self.engine.clone(),
            component: self.component.clone(),
            linker,
            manifest: self.manifest.clone(),
            limits,
            max_rounds: self.max_rounds,
            telemetry: Arc::clone(&self.telemetry),
            clock: Arc::clone(&self.clock),
            state_max: self.state_max,
        })
    }
}

//! What a plugin copy's store holds.

use wasmtime::{ResourceLimiter, StoreLimits};

/// Who is calling the host: the plugin and the world of the copy.
#[derive(Debug, Clone)]
pub struct Caller {
    /// The plugin ID.
    pub plugin: String,
    /// The world of the copy; `None` at instance scope.
    pub world: Option<String>,
    /// The region key of the copy; 0 below region scope.
    pub region: u64,
    /// The row size of each component that the plugin's manifest defines.
    pub components: std::collections::BTreeMap<String, usize>,
}

/// The limits of a copy, which also count the linear memory it holds.
pub struct MemoryLimits {
    limits: StoreLimits,
    /// Bytes of all linear memories of the copy.
    pub held: usize,
}

impl MemoryLimits {
    /// Counts from nothing under `limits`.
    pub(crate) const fn new(limits: StoreLimits) -> Self {
        Self { limits, held: 0 }
    }
}

impl ResourceLimiter for MemoryLimits {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let grows = self.limits.memory_growing(current, desired, maximum)?;
        if grows {
            self.held = self.held.saturating_add(desired.saturating_sub(current));
        }
        Ok(grows)
    }

    fn memory_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        self.limits.memory_grow_failed(error)
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.limits.table_growing(current, desired, maximum)
    }

    fn table_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        self.limits.table_grow_failed(error)
    }

    fn instances(&self) -> usize {
        self.limits.instances()
    }

    fn tables(&self) -> usize {
        self.limits.tables()
    }

    fn memories(&self) -> usize {
        self.limits.memories()
    }
}

/// The store data of one plugin copy.
pub struct Ctx {
    /// Memory limits for the copy.
    pub limits: MemoryLimits,
    /// Set after the soft deadline passed in the current call.
    pub overrun: bool,
    /// Who this copy is.
    pub caller: Caller,
    /// The code of this copy, which a job runs a fresh copy of.
    pub shared: std::sync::Arc<crate::plugin::host::copy::Shared>,
    /// The current call decides events: host imports that write, and contract
    /// functions not marked read-only, return an error
    /// ([ADR 0048](../../docs/adr/0048-read-only-calls-in-decide.md)).
    pub deciding: bool,
    /// Calls to another scope that this call has made so far.
    pub queued: u32,
    /// Most calls to another scope in one call (`tick.max-call-rounds`).
    pub max_rounds: u32,
    /// The spans that this call has open.
    pub spans: crate::plugin::host::telemetry::OpenSpans,
    /// The blocks of the world that a claim call is for, only while it runs.
    pub level: Option<Box<crate::kernel::Level>>,
    /// The epoch counter of the engine.
    pub ticks: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// The epoch at which the current call passes its deadline.
    pub deadline_at: u64,
}

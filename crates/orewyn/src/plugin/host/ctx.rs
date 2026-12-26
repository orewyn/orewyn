//! What a plugin copy's store holds.

use wasmtime::{ResourceLimiter, StoreLimits};

/// Who is calling the host.
#[derive(Debug, Clone)]
pub struct Caller {
    /// The plugin ID.
    pub plugin: String,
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
    /// Who holds the claims of the shared cache: this copy.
    pub(crate) holder: u64,
    /// When the current call started.
    pub(crate) started: std::time::Instant,
    /// The spans that this call has open.
    pub spans: crate::plugin::host::telemetry::OpenSpans,
    /// The view that this call reads.
    pub reading: crate::kernel::Reading,
    /// The blocks of the world that a claim call is for, only while it runs.
    pub level: Option<Box<crate::kernel::Level>>,
}

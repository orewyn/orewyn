//! What one plugin copy may hold, and what one call may make the host copy
//! ([ADR-0526](../../../docs/adr/ADR-0526-a-memory-limit-holds-for-the-whole-copy.md)).

use wasmtime::{ResourceLimiter, Store, StoreLimits, StoreLimitsBuilder};

/// Most that one call hands the host, whatever the memory limit: Wasmtime's own default.
const MAX_CALL_BYTES: usize = 128 << 20;

/// The limits of a copy, which also count the linear memory it holds.
pub struct MemoryLimits {
    /// The counts of instances, memories and tables, and the size of each table.
    counts: StoreLimits,
    /// Most bytes of all linear memories of the copy together.
    most: usize,
    /// Bytes of all linear memories of the copy.
    pub held: usize,
}

impl MemoryLimits {
    /// Limits of `memory_mib`, counted from nothing.
    pub(crate) fn new(memory_mib: u32) -> Self {
        Self {
            counts: StoreLimitsBuilder::new().trap_on_grow_failure(true).build(),
            most: (memory_mib as usize) << 20,
            held: 0,
        }
    }
}

impl ResourceLimiter for MemoryLimits {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let held = self.held.saturating_add(desired.saturating_sub(current));
        if held > self.most {
            return Err(wasmtime::Error::msg(format!(
                "the memories of the copy would hold {held} bytes, over its limit of {}",
                self.most
            )));
        }
        let grows = self.counts.memory_growing(current, desired, maximum)?;
        if grows {
            self.held = held;
        }
        Ok(grows)
    }

    fn memory_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        self.counts.memory_grow_failed(error)
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.counts.table_growing(current, desired, maximum)
    }

    fn table_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        self.counts.table_grow_failed(error)
    }

    fn instances(&self) -> usize {
        self.counts.instances()
    }

    fn tables(&self) -> usize {
        self.counts.tables()
    }

    fn memories(&self) -> usize {
        self.counts.memories()
    }
}

/// Puts the limits of a copy on its store. What a call copies out of the plugin, as arguments
/// or as a result, costs at most the memory limit: Wasmtime counts it before it reserves it.
pub(crate) fn bind<T: 'static>(store: &mut Store<T>, limits: fn(&mut T) -> &mut MemoryLimits) {
    let most = limits(store.data_mut()).most;
    store.set_hostcall_fuel(most.min(MAX_CALL_BYTES));
    store.limiter(move |data| limits(data));
}

#[cfg(test)]
mod tests;

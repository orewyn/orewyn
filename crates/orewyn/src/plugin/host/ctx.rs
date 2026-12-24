//! What a plugin copy's store holds.

use wasmtime::StoreLimits;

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

/// The store data of one plugin copy.
pub struct Ctx {
    /// Memory limits for the copy.
    pub limits: StoreLimits,
    /// Set after the soft deadline passed in the current call.
    pub overrun: bool,
    /// Who this copy is.
    pub caller: Caller,
    /// The current call decides events: host imports that write, and contract
    /// functions not marked read-only, return an error
    /// ([ADR 0048](../../docs/adr/0048-read-only-calls-in-decide.md)).
    pub deciding: bool,
    /// Calls to another scope that this call has made so far.
    pub queued: u32,
    /// Most calls to another scope in one call (`tick.max-call-rounds`).
    pub max_rounds: u32,
    /// The epoch counter of the engine.
    pub ticks: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// The epoch at which the current call passes its deadline.
    pub deadline_at: u64,
}

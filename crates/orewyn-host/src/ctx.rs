//! What a plugin copy's store holds.

use crate::plugin::host::limits::MemoryLimits;

/// Who is calling the host.
#[derive(Debug, Clone)]
pub struct Caller {
    /// The plugin ID.
    pub plugin: String,
    /// The row size of each component that the plugin's manifest defines.
    pub components: std::collections::BTreeMap<String, usize>,
    /// The number of the call that runs, from 1 for each plugin; 0 before the first.
    pub call: u64,
    /// The manifest asks for `host:blocks/write`.
    pub changes_blocks: bool,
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
    /// ([ADR-0041](../../docs/adr/ADR-0041-read-only-calls-in-decide.md)).
    pub deciding: bool,
    /// The current call is a tick call that may write: only it can send writes and events,
    /// so that nothing leaves a contract call, a hook or a spare copy.
    pub(crate) sends: bool,
    /// The events that a job copy raised: its answer.
    pub(crate) job_raised: Vec<(String, Vec<u8>)>,
    /// Who holds the claims of the shared cache: this copy.
    pub(crate) holder: u64,
    /// When the current call started.
    pub(crate) started: std::time::Instant,
    /// The spans that this call has open.
    pub spans: crate::plugin::host::telemetry::OpenSpans,
    /// The view that this call reads.
    pub reading: crate::kernel::Reading,
    /// The blocks of the world that a claim call is for, only while it runs.
    pub level: Option<crate::kernel::Lent>,
}

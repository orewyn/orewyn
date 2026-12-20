//! What a plugin copy's store holds.

use wasmtime::StoreLimits;

/// Who is calling the host: the plugin and the world of the copy.
#[derive(Debug, Clone)]
pub struct Caller {
    /// The plugin ID.
    pub plugin: String,
    /// The world of the copy; `None` at instance scope.
    pub world: Option<String>,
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
}

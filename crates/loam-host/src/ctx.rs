//! What a plugin copy's store holds.

use wasmtime::StoreLimits;

/// The store data of one plugin copy.
pub struct Ctx {
    /// Memory limits for the copy.
    pub limits: StoreLimits,
    /// Set after the soft deadline passed in the current call.
    pub overrun: bool,
}

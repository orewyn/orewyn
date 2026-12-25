//! The untyped side of a contract: the call that a WebAssembly caller
//! makes and a WebAssembly provider answers.

use crate::plugin::contracts::error::ContractError;
use crate::plugin::contracts::value::Value;

/// A contract seen as named functions over [`Value`]s.
pub trait DynContract: Send + Sync {
    /// Calls `function` (a WIT function name such as `greet`) with `args`.
    ///
    /// # Errors
    ///
    /// The provider's error, or why the call could not be made.
    fn call(&self, function: &str, args: Vec<Value>) -> Result<Value, ContractError>;

    /// As [`DynContract::call`], but waits for a provider that is busy. Only for a
    /// caller that is in no plugin call, else two could wait for each other.
    ///
    /// # Errors
    ///
    /// As [`DynContract::call`].
    fn call_waiting(&self, function: &str, args: Vec<Value>) -> Result<Value, ContractError> {
        self.call(function, args)
    }

    /// Whether the provider runs one copy for each region. A call from a
    /// region copy to a provider that is not at region scope is a queued
    /// call ([ADR 0068](../../../docs/adr/0068-queued-calls-run-in-the-documented-order.md)).
    fn at_region_scope(&self) -> bool {
        false
    }
}

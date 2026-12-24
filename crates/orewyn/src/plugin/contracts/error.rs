//! Why a contract call failed. Every call returns a result, so a failing
//! provider gives its caller an error and the instance continues.

use crate::plugin::contracts::value::Handle;

/// The error of a contract call.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ContractError {
    /// No enabled plugin provides the contract.
    #[error("unavailable: no plugin provides {0}")]
    Unavailable(String),
    /// The provider runs at world scope and has no copy in the world of the call.
    #[error("unavailable in this world")]
    UnavailableInWorld,
    /// The provider is in a call already; use events for callbacks.
    #[error("busy: {0} is in a call")]
    Busy(String),
    /// A handle is stale or was never issued.
    #[error("invalid handle {0:?}")]
    InvalidHandle(Handle),
    /// The provider returned an error.
    #[error("{0}")]
    Failed(String),
    /// The provider trapped; the host started a new copy.
    #[error("the provider trapped: {0}")]
    Trapped(String),
    /// The call does not match the contract: a wrong function or argument.
    #[error("bad call: {0}")]
    BadCall(String),
}

/// Why a provider could not be registered.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RegistryError {
    /// The contract is not one that the generator knows.
    #[error("unknown contract {0}")]
    Unknown(String),
    /// An exclusive contract has a provider already.
    #[error("{contract} is exclusive: {first} provides it, so {second} cannot")]
    Exclusive {
        /// The contract.
        contract: String,
        /// The first provider.
        first: String,
        /// The one that came second.
        second: String,
    },
}

//! The Rust side of the WIT contracts.
//!
//! The build script reads `wit/` and writes [`generated`]: for each contract one
//! trait, a guard that checks handles, an adapter for callers that use dynamic
//! values, and a proxy for providers that do
//! ([ADR-2599](../../../../docs/adr/ADR-2599-generated-contract-code-is-built.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod args;
mod dynamic;
mod error;
mod registry;
mod value;

/// One module for each contract in `wit/`.
pub mod generated {
    include!(concat!(env!("OUT_DIR"), "/contracts.rs"));
}

pub use dynamic::DynContract;
pub use error::{ContractError, RegistryError};
pub use registry::{ContractInfo, Registry};
pub use value::{Handle, HandleCheck, Value};

/// The contract IDs and versions that `wit/` defines, from the generator.
pub use generated::CONTRACTS;

/// Whether a contract has a function of this name. A component declares the functions of
/// each import itself, so the name alone says nothing about the contract it came under.
#[must_use]
pub fn declares(contract: &str, function: &str) -> bool {
    CONTRACTS
        .iter()
        .find(|c| c.id == contract)
        .is_some_and(|c| c.functions.contains(&function))
}

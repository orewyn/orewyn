//! The engine contracts: the contracts that the core defines and calls.

/// The contracts that `wit/` marks `orewyn:contract engine`, listed when the crate is built.
pub const ENGINE_CONTRACTS: &[&str] = include!(concat!(env!("OUT_DIR"), "/engine_contracts.rs"));

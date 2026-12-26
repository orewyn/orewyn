//! The module of a contract that the host links with static types.

use std::fmt::Write as _;

use super::emit::HEADER;
use super::model::Contract;

/// Writes what the registry knows about the contract, which is all such a module holds.
pub(super) fn info(o: &mut String, c: &Contract, exclusive: bool, functions: &str) {
    let _ = write!(
        o,
        "{HEADER}//! The contract `{id}` version {version}. The host links each function with static types.\n\n\
         use crate::plugin::contracts::ContractInfo;\n\n\
         /// What the registry knows about this contract.\n\
         pub const INFO: ContractInfo = ContractInfo {{ id: \"{id}\", version: \"{version}\", exclusive: {exclusive}, engine: {engine}, functions: &[{functions}] }};\n",
        id = c.id,
        version = c.version,
        exclusive = exclusive,
        engine = c.engine,
    );
}

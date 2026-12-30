//! The host contracts that add to the data of the instance: loot tables, recipes and
//! advancements.

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::{host_advancements, host_loot, host_recipes};

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match contract {
        "host:loot/tables" => host_loot::call(worlds, by, function, args),
        "host:advancements/tree" => host_advancements::call(worlds, by, function, args),
        _ => host_recipes::call(worlds, by, function, args),
    }
}

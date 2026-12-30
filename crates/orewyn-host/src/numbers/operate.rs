//! Stop, save and the idle timeout: the functions of `host:instance/operate`.

use crate::kernel::Operation;
use crate::plugin::contracts::ContractError;

use super::{Call, Import};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_worlds::done_unit;

fn operate(call: &Call<'_>, operation: Operation) -> Result<(), ContractError> {
    let (worlds, by) = call.by();
    done_unit(worlds.operate(&by, operation))
}

/// Defines one function of the contract.
pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "stop" => import.answer(|call, (): ()| operate(call, Operation::Stop)),
        "save-all" => import.answer(|call, (): ()| {
            let (worlds, by) = call.by();
            worlds.save_instance(&by).map_err(failed)
        }),
        "set-autosave" => {
            import.answer(|call, (on,): (bool,)| operate(call, Operation::Autosave(on)))
        }
        "set-idle-timeout" => {
            import.answer(|call, (minutes,): (u32,)| operate(call, Operation::IdleTimeout(minutes)))
        }
        _ => return None,
    })
}

//! Stop, save and the idle timeout: the functions of `host:instance/operate`.

use crate::kernel::InstanceOp;
use crate::plugin::contracts::ContractError;

use super::{Call, Import};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_worlds::done_unit;

fn operate(call: &Call<'_>, op: InstanceOp) -> Result<(), ContractError> {
    let (worlds, by) = call.by();
    done_unit(worlds.operate(&by, op))
}

/// Defines one function of the contract.
pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "stop" => import.answer(|call, (): ()| operate(call, InstanceOp::Stop)),
        "save-all" => import.answer(|call, (): ()| {
            let (worlds, by) = call.by();
            worlds.save_instance(&by).map_err(failed)
        }),
        "set-autosave" => {
            import.answer(|call, (on,): (bool,)| operate(call, InstanceOp::Autosave(on)))
        }
        "set-idle-timeout" => import
            .answer(|call, (minutes,): (u32,)| operate(call, InstanceOp::IdleTimeout(minutes))),
        _ => return None,
    })
}

//! The ticks of the instance: the functions of `host:instance/manage`.

use crate::kernel::{Operation, TickChange};
use crate::plugin::contracts::ContractError;

use super::{Call, Import};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_worlds::done_unit;

/// The rates that vanilla's `/tick rate` takes.
const RATES: std::ops::RangeInclusive<f32> = 1.0..=10_000.0;

fn change(call: &Call<'_>, change: TickChange) -> Result<(), ContractError> {
    let (worlds, by) = call.by();
    done_unit(worlds.operate(&by, Operation::Ticks(change)))
}

/// Defines one function of the contract.
pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "set-tick-rate" => import.answer(|call, (rate,): (f32,)| {
            if !RATES.contains(&rate) {
                return Err(failed(format!("a tick rate is 1 to 10000, not {rate}")));
            }
            change(call, TickChange::Rate(rate))
        }),
        "set-frozen" => {
            import.answer(|call, (frozen,): (bool,)| change(call, TickChange::Frozen(frozen)))
        }
        "step" => import.answer(|call, (ticks,): (u32,)| change(call, TickChange::Step(ticks))),
        "sprint" => import.answer(|call, (ticks,): (u32,)| change(call, TickChange::Sprint(ticks))),
        _ => return None,
    })
}

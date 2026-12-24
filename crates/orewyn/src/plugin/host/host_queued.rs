//! The host contracts whose calls queue something for a later tick: `host:bus/send` and
//! `host:schedule/timers`, and `host:rays/query`, which answers in the call.

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};

use crate::plugin::host::host_api::{bad, failed};

/// Answers `host:bus/send`.
pub(crate) fn bus(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let sent = match (function, args) {
        ("send", [Value::Handle(to), Value::Bytes(payload)]) => worlds.bus_send(by, *to, payload),
        ("send-region", [Value::U64(to), Value::Bytes(payload)]) => {
            worlds.bus_send_region(by, *to, payload)
        }
        (f, _) => return Err(bad(f)),
    };
    sent.map(|()| Value::Unit).map_err(failed)
}

/// Answers `host:schedule/timers`.
pub(crate) fn timers(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (function, args) {
        ("after" | "every", [Value::Str(name), Value::U32(ticks)]) => worlds
            .schedule(by, name, *ticks, function == "every")
            .map(|()| Value::Unit)
            .map_err(failed),
        ("cancel", [Value::Str(name)]) => {
            worlds.unschedule(by, name).map(Value::Bool).map_err(failed)
        }
        (f, _) => Err(bad(f)),
    }
}

/// Answers `host:rays/query`.
pub(crate) fn rays(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let ("trace", [Value::Handle(world), Value::Bytes(rays)]) = (function, args) else {
        return Err(bad(function));
    };
    let (world, _) = worlds
        .row_of(*world)
        .ok_or_else(|| failed("not a live world handle"))?;
    let hits = worlds.trace(by.plugin, &world, rays).map_err(failed)?;
    Ok(Value::Bytes(hits))
}

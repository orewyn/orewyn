//! The host contract `host:views/read`: which view a plugin reads.

use crate::kernel::Worlds;
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{bad, failed};

pub(crate) fn call(
    live: &Worlds,
    data: &Ctx,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let plugin = &data.caller.plugin;
    let number = match (function, args) {
        ("number", []) => data.reading.of(live, plugin).view_number(),
        ("latest", []) => data.reading.latest(live, plugin),
        ("keep", [Value::Str(lost)]) => data.reading.keep(live, plugin, lost).map_err(failed)?,
        _ => return Err(bad(function)),
    };
    Ok(Value::U64(number))
}

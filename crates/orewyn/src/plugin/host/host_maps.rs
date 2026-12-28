//! The host contract `host:maps/write`
//! ([ADR-0763](../../../../../docs/adr/ADR-0763-a-plugin-makes-the-new-map.md)).

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (function, args) {
        (
            "create",
            [
                Value::Handle(w),
                Value::S32(x),
                Value::S32(z),
                Value::U8(scale),
            ],
        ) => worlds
            .create_map(by, *w, [*x, *z], *scale)
            .map(Value::S32)
            .map_err(failed),
        _ => Err(bad(function)),
    }
}

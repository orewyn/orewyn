//! `host:blocks/write.claim-point` and `release-point`.

use uuid::Uuid;

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::failed;

/// Answers both: the arguments after the world are the mob and the block.
pub(crate) fn hold(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    world: Handle,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [Value::Str(mob), Value::S32(x), Value::S32(y), Value::S32(z)] = args else {
        return Err(failed(format!("wrong arguments for `{function}`")));
    };
    let mob = Uuid::parse_str(mob).map_err(|_| failed(format!("`{mob}` is not a UUID")))?;
    let pos = [*x, *y, *z];
    let asked = if function == "claim-point" {
        worlds.claim_point(by, world, mob, pos).map(Value::U64)
    } else {
        worlds
            .release_point(by, world, mob, pos)
            .map(|()| Value::Unit)
    };
    asked.map_err(failed)
}

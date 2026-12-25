//! The check that a region copy stays in its region.

use crate::plugin::contracts::{ContractError, Value};

use crate::kernel::Worlds;
use crate::plugin::host::ctx::Caller;
use crate::plugin::host::host_api::failed;

/// A region copy cannot reach a player of another region: the handle in
/// any argument must belong to its own region.
pub(crate) fn outside_region(
    worlds: &Worlds,
    caller: &Caller,
    args: &[Value],
) -> Result<(), ContractError> {
    if caller.region == 0 {
        return Ok(());
    }
    let own = caller.world.as_deref().unwrap_or_default();
    for a in args {
        if let Value::Handle(h) = a
            && worlds
                .region_of(*h)
                .is_some_and(|(w, r)| w != own || r != caller.region)
        {
            return Err(failed("outside-region"));
        }
    }
    Ok(())
}

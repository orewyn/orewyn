//! The ticks that `host:blocks/write.schedule-ticks` takes.

use orewyn_shared::world::ticks::TickPriority;

use super::ints;
use crate::kernel::AskedTick;
use crate::plugin::contracts::ContractError;

/// Ticks as `host:blocks` packs them: x, y, z, the delay, the priority and 1 for a fluid.
pub(super) fn unpack(bytes: &[u8]) -> Result<Vec<AskedTick>, ContractError> {
    let asked = ints::<6>(bytes)?.into_iter();
    Ok(asked
        .map(|[x, y, z, delay, priority, fluid]| AskedTick {
            pos: [x, y, z],
            delay: delay.cast_unsigned(),
            priority: TickPriority::from_value(priority),
            fluid: fluid != 0,
        })
        .collect())
}

//! 4766: the time of day is the total ticks of the overworld clock.

use crate::wire::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::bool_tag;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt_values::int;
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, level)),
    ..Fixer::new(4766, "move the day time to the world clocks")
};

#[expect(clippy::unnecessary_wraps, reason = "a walker callback")]
fn level(level: &mut NbtCompound) -> Result<(), FixError> {
    let ticks = int(level, "DayTime").or_else(|| int(level, "Time"));
    level.remove("DayTime");
    let clock = NbtCompound::new()
        .with("total_ticks", Nbt::Long(ticks.unwrap_or(0)))
        .with("paused", bool_tag(false));
    let clocks = NbtCompound::new().with("minecraft:overworld", Nbt::Compound(clock));
    level.insert("world_clocks", Nbt::Compound(clocks));
    Ok(())
}

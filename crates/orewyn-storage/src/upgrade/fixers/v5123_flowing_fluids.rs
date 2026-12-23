//! 5123: scheduled fluid ticks name the fluid, not its flowing form.

use orewyn_protocol::NbtCompound;

use crate::upgrade::fixer::{FixError, Fixer};
use crate::upgrade::nbt::{each, rename_value};

const TABLE: &[(&str, &str)] = &[
    ("minecraft:flowing_water", "minecraft:water"),
    ("minecraft:flowing_lava", "minecraft:lava"),
];

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    ..Fixer::new(5123, "remove the flowing fluid types")
};

fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    each(chunk, "fluid_ticks", |tick| {
        rename_value(tick, "i", TABLE);
        Ok(())
    })
}

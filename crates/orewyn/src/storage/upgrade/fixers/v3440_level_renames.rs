//! 3440: the experimental 1.20 overworld preset is the overworld, and its flag is gone.

use crate::protocol::{Nbt, NbtCompound};

use super::feature_flags;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::{child, rename_value};
use crate::storage::upgrade::walk;

const TABLE: &[(&str, &str)] = &[("minecraft:overworld_update_1_20", "minecraft:overworld")];

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, level)),
    ..Fixer::new(3440, "replace the experimental 1.20 overworld")
};

fn level(level: &mut NbtCompound) -> Result<(), FixError> {
    feature_flags::remove(level, "minecraft:update_1_20")?;
    walk::generators(level, |g| {
        child(g, "biome_source", |source| {
            if source.get("type").and_then(Nbt::as_str) == Some("minecraft:multi_noise") {
                rename_value(source, "preset", TABLE);
            }
            Ok(())
        })
    })
}

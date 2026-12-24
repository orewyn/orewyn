//! 5122: every generated overworld chunk blends with new terrain, so its blending data is
//! made again with the height of its terrain.

use crate::protocol::{Nbt, NbtCompound};

use super::blending;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt_values::{flag, name_or};

/// Statuses with no terrain to blend with.
const SKIP: [&str; 5] = [
    "minecraft:empty",
    "minecraft:structure_starts",
    "minecraft:structure_references",
    "minecraft:noise_biomes",
    "minecraft:biomes",
];

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    ..Fixer::new(5122, "set the blending data")
};

#[expect(clippy::unnecessary_wraps, reason = "a fixer hook")]
fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    chunk.remove("blending_data");
    if !blending::is_overworld(chunk) || chunk.get("status").is_none() {
        return Ok(());
    }
    let skip = |s: &str| SKIP.contains(&s);
    let sections = if skip(&name_or(chunk, "status", "empty")) {
        chunk
            .get("retrogen")
            .and_then(Nbt::as_compound)
            .filter(|r| !skip(&name_or(r, "target_status", "empty")))
            .map(|r| {
                if flag(r, "has_below_zero_retrogen") {
                    (0, 16)
                } else {
                    (-4, 20)
                }
            })
    } else {
        Some((-4, 20))
    };
    if let Some((min, max)) = sections {
        let data = NbtCompound::new()
            .with("min_section", Nbt::Int(min))
            .with("max_section", Nbt::Int(max));
        chunk.insert("blending_data", Nbt::Compound(data));
    }
    Ok(())
}

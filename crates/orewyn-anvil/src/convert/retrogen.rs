//! A `retrogen` that the upgrade from an older version left in a chunk, for the next load
//! of a vanilla server to work off.

use crate::wire::{Nbt, NbtCompound};

/// What reading a chunk does in place of its `retrogen`, with the `target_status`.
#[derive(Debug, Clone, Copy)]
pub enum Retrogen<'a> {
    /// Only the biomes of each block are missing.
    Biomes(&'a str),
    /// The chunk is from before 1.18, when the world started at y 0. `--forceUpgrade`
    /// keeps its blocks and leaves a low `status`, and `empty` chunks have no `yPos`.
    BelowZero(&'a str),
}

impl<'a> Retrogen<'a> {
    pub fn of(chunk: &'a NbtCompound) -> Option<Self> {
        let retrogen = chunk.get("retrogen").and_then(Nbt::as_compound)?;
        let target = retrogen.get("target_status").and_then(Nbt::as_str)?;
        if matches!(retrogen.get("has_below_zero_retrogen"), Some(Nbt::Byte(1))) {
            return Some(Self::BelowZero(target));
        }
        let Some(Nbt::List(rerun)) = retrogen.get("statuses_to_rerun") else {
            return None;
        };
        let only_biomes = matches!(rerun.items(), [s] if s.as_str() == Some("minecraft:biomes"));
        let status = chunk.get("status").and_then(Nbt::as_str);
        (status == Some("minecraft:noise_biomes") && only_biomes).then_some(Self::Biomes(target))
    }

    /// The status that the chunk has once it is read.
    pub const fn status(self) -> &'a str {
        match self {
            Self::Biomes(target) | Self::BelowZero(target) => target,
        }
    }
}

/// Whether reading this chunk makes its biomes from the 4x4x4 ones: vanilla has not made
/// them yet for a section that only has `noise_biomes`.
pub fn needs_biomes(chunk: &NbtCompound) -> bool {
    let Some(Nbt::List(sections)) = chunk.get("sections") else {
        return false;
    };
    Retrogen::of(chunk).is_some()
        && sections
            .items()
            .iter()
            .filter_map(Nbt::as_compound)
            .any(|s| s.get("noise_biomes").is_some() && s.get("biomes").is_none())
}

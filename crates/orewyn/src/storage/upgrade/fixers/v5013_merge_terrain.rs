//! 5013: `noise`, `surface` and `carvers` are one status, `terrain`. A chunk stopped
//! half way through loses its blocks and is generated again from its biomes.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::{child, each};
use crate::storage::upgrade::nbt_values::{int, name_or};

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    ..Fixer::new(5013, "merge the terrain chunk statuses")
};

fn half_done(status: &str) -> bool {
    matches!(status, "minecraft:noise" | "minecraft:surface")
}

fn merged(status: &str) -> &str {
    match status {
        "minecraft:carvers" => "minecraft:terrain",
        s if half_done(s) => "minecraft:biomes",
        s => s,
    }
}

/// Rewrites the status at `key` and returns the old one.
fn fix_status(c: &mut NbtCompound, key: &str) -> String {
    let old = name_or(c, key, "empty");
    c.insert(key, Nbt::String(merged(&old).to_owned()));
    old
}

fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    let old = fix_status(chunk, "Status");
    let mut target = None;
    child(chunk, "below_zero_retrogen", |r| {
        target = Some(fix_status(r, "target_status"));
        Ok(())
    })?;
    let target_half_done = target.as_deref().is_some_and(half_done);
    if !half_done(&old) && !target_half_done {
        return Ok(());
    }
    // A chunk from the old bottom keeps the blocks that were there before 1.18.
    let keep_old_terrain = target.is_some() && !target_half_done;
    chunk.remove("Heightmaps");
    chunk.remove("blending_data");
    each(chunk, "sections", |s| {
        if !(keep_old_terrain && int(s, "Y").unwrap_or(0) >= 0) {
            s.remove("block_states");
        }
        Ok(())
    })
}

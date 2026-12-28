//! 5116: the 4x4x4 biomes of a chunk section are its `noise_biomes`. A chunk that had
//! them goes back to that status, with a `retrogen` that makes the per block biomes again.

use crate::wire::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{bool_tag, rename_key};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::each;
use crate::storage::upgrade::nbt_values::{list, name_or};

const NOISE_BIOMES: &str = "minecraft:noise_biomes";
const BIOMES: &str = "minecraft:biomes";
/// Every status in order, as of this step.
const STATUSES: [&str; 11] = [
    "minecraft:empty",
    "minecraft:structure_starts",
    "minecraft:structure_references",
    NOISE_BIOMES,
    BIOMES,
    "minecraft:terrain",
    "minecraft:features",
    "minecraft:initialize_light",
    "minecraft:light",
    "minecraft:spawn",
    "minecraft:full",
];

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    ..Fixer::new(5116, "move the biomes to noise biomes")
};

fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    each(chunk, "sections", |s| {
        rename_key(s, "biomes", "noise_biomes");
        Ok(())
    })?;
    rename_key(chunk, "Status", "status");
    if chunk.get("status").and_then(Nbt::as_str) == Some(BIOMES) {
        chunk.insert("status", Nbt::String(NOISE_BIOMES.to_owned()));
    }
    rename_key(chunk, "below_zero_retrogen", "retrogen");
    retrogen(chunk)
}

fn text(s: &str) -> Nbt {
    Nbt::String(s.to_owned())
}

/// The statuses to run again for a chunk at `status` on its way to `target`.
fn to_rerun(status: &str, target: &str, has_biomes: bool) -> Vec<Nbt> {
    let mut out = Vec::new();
    let mut after = false;
    for s in STATUSES {
        if after || (has_biomes && s == BIOMES) {
            out.push(text(s));
        }
        if s == target {
            break;
        }
        after |= s == status;
    }
    out
}

fn retrogen(chunk: &mut NbtCompound) -> Result<(), FixError> {
    let status = name_or(chunk, "status", "empty");
    let has_biomes = !STATUSES[..4].contains(&status.as_str());
    let old = chunk.get("retrogen").and_then(Nbt::as_compound);
    let new = if let Some(old) = old {
        let target = name_or(old, "target_status", "empty");
        let rerun = list("statuses_to_rerun", to_rerun(&status, &target, has_biomes))?;
        old.clone()
            .with("statuses_to_rerun", rerun)
            .with("has_below_zero_retrogen", bool_tag(true))
    } else if has_biomes {
        NbtCompound::new()
            .with(
                "statuses_to_rerun",
                list("statuses_to_rerun", vec![text(BIOMES)])?,
            )
            .with("target_status", text(&status))
    } else {
        return Ok(());
    };
    if has_biomes {
        chunk.insert("status", text(NOISE_BIOMES));
    }
    chunk.insert("retrogen", Nbt::Compound(new));
    Ok(())
}

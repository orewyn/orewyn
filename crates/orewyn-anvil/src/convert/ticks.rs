//! The `block_ticks` and `fluid_ticks` lists of a chunk: compounds of `i` (the name), `x`, `y`,
//! `z`, `t` (the delay) and `p` (the priority).

use crate::wire::Nbt;
use orewyn_shared::world::ticks::{SavedTick, TickPriority};
use orewyn_shared::world::{BlockPos, ChunkPos};

use super::bad;
use crate::error::AnvilError;

/// Reads a list of ticks. A tick of a position outside the chunk is dropped, as vanilla does.
pub(super) fn read(
    list: Option<&Nbt>,
    chunk: ChunkPos,
    what: &str,
) -> Result<Vec<SavedTick>, AnvilError> {
    let mut out = Vec::new();
    let Some(Nbt::List(list)) = list else {
        return Ok(out);
    };
    for item in list.items() {
        let c = item
            .as_compound()
            .ok_or_else(|| bad(what, "a scheduled tick is not a compound"))?;
        let int = |key: &str| match c.get(key) {
            Some(Nbt::Int(v)) => Ok(*v),
            _ => Err(bad(what, format!("a scheduled tick has no {key}"))),
        };
        let pos = BlockPos {
            x: int("x")?,
            y: int("y")?,
            z: int("z")?,
        };
        let name = c
            .get("i")
            .and_then(Nbt::as_str)
            .ok_or_else(|| bad(what, "a scheduled tick has no name"))?;
        let tick = SavedTick {
            pos,
            // ponytail: Orewyn saved these two names before #3762, at a data version that no
            // upgrade fixer reaches; drop them with the first release.
            name: match name {
                "minecraft:flowing_water" => "minecraft:water",
                "minecraft:flowing_lava" => "minecraft:lava",
                other => other,
            }
            .to_owned(),
            delay: int("t")?,
            priority: TickPriority::from_value(int("p")?),
        };
        if ChunkPos::of_block(pos.x, pos.z) == chunk {
            out.push(tick);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{NbtCompound, NbtList};

    #[test]
    fn a_tick_that_names_a_flowing_fluid_is_one_of_the_fluid() {
        let mut tick = NbtCompound::new();
        tick.insert("i", Nbt::String("minecraft:flowing_lava".into()));
        for key in ["x", "y", "z", "t", "p"] {
            tick.insert(key, Nbt::Int(0));
        }
        let list = NbtList::new(vec![Nbt::Compound(tick)]).unwrap();
        let read = read(Some(&Nbt::List(list)), ChunkPos { x: 0, z: 0 }, "test").unwrap();
        assert_eq!(read[0].name, "minecraft:lava");
    }
}

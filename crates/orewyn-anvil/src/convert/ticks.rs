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
            name: name.to_owned(),
            delay: int("t")?,
            priority: TickPriority::from_value(int("p")?),
        };
        if ChunkPos::of_block(pos.x, pos.z) == chunk {
            out.push(tick);
        }
    }
    Ok(out)
}

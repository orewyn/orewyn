//! The scheduled ticks of a chunk as bytes.

use crate::world::prelude::*;

use super::reader::{Reader, put_blob};
use crate::world::error::WorldError;
use crate::world::pos::BlockPos;
use crate::world::ticks::{ChunkTicks, SavedTick, TickPriority};

/// The fewest bytes that one tick takes.
const LEAST: usize = 21;

pub(super) fn put_ticks(out: &mut Vec<u8>, ticks: &ChunkTicks) {
    for list in [&ticks.blocks, &ticks.fluids] {
        out.extend(u32::try_from(list.len()).unwrap_or(u32::MAX).to_le_bytes());
        for t in list {
            for v in [t.pos.x, t.pos.y, t.pos.z, t.delay] {
                out.extend(v.to_le_bytes());
            }
            out.push(t.priority.value().cast_unsigned());
            put_blob(out, t.name.as_bytes());
        }
    }
}

pub(super) fn get_ticks(r: &mut Reader) -> Result<ChunkTicks, WorldError> {
    Ok(ChunkTicks {
        blocks: get_list(r)?,
        fluids: get_list(r)?,
    })
}

fn get_list(r: &mut Reader) -> Result<Vec<SavedTick>, WorldError> {
    let n = r.count(LEAST)?;
    (0..n)
        .map(|_| {
            let pos = BlockPos {
                x: r.i32()?,
                y: r.i32()?,
                z: r.i32()?,
            };
            let delay = r.i32()?;
            let priority = TickPriority::from_value(i32::from(r.u8()?.cast_signed()));
            let name = core::str::from_utf8(r.blob()?)
                .map_err(|_| WorldError::Malformed("the name of a tick is not UTF-8"))?
                .to_owned();
            Ok(SavedTick {
                pos,
                name,
                delay,
                priority,
            })
        })
        .collect()
}

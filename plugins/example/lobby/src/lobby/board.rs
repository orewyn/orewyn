//! The departure clock: seconds to the next airship, written in blocks with
//! `loam::kit::blocktext` and placed with `set_blocks`.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec::Vec;

use loam::kit::blocktext::{self, Spacing};
use loam::kit::geom::{BlockPos, Facing};
use loam::kit::shapes::{self, Fill};
use loam::prelude::*;

use crate::layout::{CLOCK, CLOCK_WIDTH};

/// The board's blocks for a number of seconds: the dark board, then the lit digits on it.
fn blocks(seconds: u64) -> BTreeMap<BlockPos, bool> {
    let low_right = CLOCK.offset(0, -7, 1 - CLOCK_WIDTH);
    let board = shapes::cuboid(CLOCK, low_right, Fill::Solid).unwrap_or_default();
    let digits = blocktext::render(
        &format!("{seconds:02}"),
        CLOCK,
        Facing::East,
        1,
        Spacing::Fixed,
    );
    let mut blocks: BTreeMap<BlockPos, bool> = board.into_iter().map(|p| (p, false)).collect();
    blocks.extend(digits.unwrap_or_default().into_iter().map(|p| (p, true)));
    blocks
}

pub fn show(ctx: &mut Ctx, seconds: u64) {
    let Some(world) = ctx.scope().world_handle() else {
        return;
    };
    let (Ok(lit), Ok(dark)) = (
        ctx.block_state("minecraft:sea_lantern"),
        ctx.block_state("minecraft:deepslate_tiles"),
    ) else {
        return;
    };
    let writes: Vec<([i32; 3], BlockState)> = blocks(seconds)
        .into_iter()
        .map(|(p, on)| ([p.x, p.y, p.z], if on { lit } else { dark }))
        .collect();
    let _ = ctx.set_blocks(world, &writes, false);
}

//! Floods the ground of the flat world and drains it again, so that the fluid queue always has
//! work: the `fluid-flood` benchmark. The sources are far enough apart that no flow meets
//! another.
#![no_std]
extern crate alloc;

use alloc::vec::Vec;

use orewyn::prelude::*;

const WORLD: &str = "orewyn:world";
/// Ticks from one flood to the next; the sources are taken away halfway.
const PERIOD: u32 = 80;
/// On the ground of `example:flat`.
const Y: i32 = 63;
/// Blocks between sources: water reaches 7.
const APART: i32 = 16;

#[orewyn::plugin(id = "test:flood")]
#[derive(Default)]
struct Flood {
    ticks: u32,
}

/// `n` positions in the smallest square grid around the origin that holds them.
fn sources(n: u32) -> impl Iterator<Item = [i32; 3]> {
    let root = n.isqrt();
    let side = if root * root < n { root + 1 } else { root }.cast_signed();
    let low = -side / 2;
    (low..low + side)
        .flat_map(move |z| (low..low + side).map(move |x| [x * APART + 8, Y, z * APART + 8]))
        .take(n as usize)
}

impl Flood {
    fn set(ctx: &mut Ctx, block: &str) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        let state = ctx.block_state(block)?;
        let n = ctx.setting_as::<u32>("sources").unwrap_or(0);
        let blocks: Vec<_> = sources(n).map(|at| (at, state)).collect();
        ctx.set_blocks(world, &blocks, true)
    }
}

#[orewyn::handlers(id = "test:flood")]
impl Flood {
    #[orewyn::tick]
    fn tick(&mut self, ctx: &mut Ctx) {
        self.ticks += 1;
        // A chunk that is not loaded yet is left out by the host, and a failed call shows in
        // the benchmark as a flood that costs nothing.
        let _ = match self.ticks % PERIOD {
            1 => Self::set(ctx, "minecraft:water"),
            x if x == PERIOD / 2 => Self::set(ctx, "minecraft:air"),
            _ => Ok(()),
        };
    }
}

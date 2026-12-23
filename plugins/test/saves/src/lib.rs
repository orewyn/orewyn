//! Keeps chunks of the default world changed, so that every save has them to write: one block in
//! each, in the smallest square of chunks around chunk 0 that holds the `chunks` setting.
#![no_std]
extern crate alloc;

use alloc::vec::Vec;

use orewyn::prelude::*;

const WORLD: &str = "orewyn:world";
/// Ticks between writes. The scenario saves as often, so each save finds every chunk changed.
const PERIOD: u32 = 20;
/// Above the ground of `example:flat`.
const Y: i32 = 100;

#[orewyn::plugin(id = "test:saves")]
#[derive(Default)]
struct Saves {
    ticks: u32,
    gold: bool,
}

/// The first block of each of `n` chunks of the square.
fn blocks(n: u32) -> impl Iterator<Item = [i32; 3]> {
    let root = n.isqrt();
    let side = if root * root < n { root + 1 } else { root }.cast_signed();
    let low = -side / 2;
    (low..low + side)
        .flat_map(move |z| (low..low + side).map(move |x| [x * 16, Y, z * 16]))
        .take(n as usize)
}

impl Saves {
    fn write(&mut self, ctx: &mut Ctx) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        // The other block each time, so that the write is a change.
        self.gold = !self.gold;
        let state = ctx.block_state(if self.gold {
            "minecraft:gold_block"
        } else {
            "minecraft:stone"
        })?;
        let n = ctx.setting_as::<u32>("chunks").unwrap_or(0);
        let blocks: Vec<_> = blocks(n).map(|at| (at, state)).collect();
        ctx.set_blocks(world, &blocks, false)
    }
}

#[orewyn::handlers(id = "test:saves")]
impl Saves {
    #[orewyn::tick]
    fn tick(&mut self, ctx: &mut Ctx) {
        self.ticks += 1;
        if self.ticks % PERIOD == 0 {
            // A chunk that is not loaded yet is left out by the host, and a failed call shows
            // in the benchmark as a save that costs nothing.
            let _ = self.write(ctx);
        }
    }
}

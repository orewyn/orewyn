//! Places blocks on the ground of the flat world and takes them away again. With water sources,
//! the default, the fluid queue always has work: the `fluid-flood` benchmark, where the sources
//! are far enough apart that no flow meets another. With a block that gives light and a short
//! period it is the `block-edit` benchmark. With the `furnaces` setting it places loaded furnaces
//! once, the `furnaces` benchmark.
#![no_std]
extern crate alloc;

use alloc::vec::Vec;

use orewyn::prelude::*;

mod furnaces;

const WORLD: &str = "orewyn:world";
/// Ticks from one placing to the next, unless `period` says otherwise; the blocks are taken
/// away halfway.
const PERIOD: u32 = 80;
/// On the ground of `example:flat`.
const Y: i32 = 63;
/// Blocks between sources, unless `apart` says otherwise: water reaches 7.
const APART: i32 = 16;
/// The tick that places the furnaces, after the chunks around spawn are loaded.
const FURNACE_TICK: u32 = 40;

#[orewyn::plugin(id = "test:flood")]
#[derive(Default)]
struct Flood {
    ticks: u32,
}

/// `n` positions in the smallest square grid around the origin that holds them.
fn sources(n: u32, apart: i32) -> impl Iterator<Item = [i32; 3]> {
    let root = n.isqrt();
    let side = if root * root < n { root + 1 } else { root }.cast_signed();
    let low = -side / 2;
    (low..low + side)
        .flat_map(move |z| (low..low + side).map(move |x| [x * apart + 8, Y, z * apart + 8]))
        .take(n as usize)
}

impl Flood {
    fn set(ctx: &mut Ctx, block: &str) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        let state = ctx.block_state(block)?;
        let n = ctx.setting_as::<u32>("sources").unwrap_or(0);
        let apart = ctx.setting_as::<i32>("apart").unwrap_or(APART);
        let blocks: Vec<_> = sources(n, apart).map(|at| (at, state)).collect();
        ctx.set_blocks(world, &blocks, true)
    }
}

#[orewyn::handlers(id = "test:flood")]
impl Flood {
    #[orewyn::tick]
    fn tick(&mut self, ctx: &mut Ctx) {
        self.ticks += 1;
        let count = ctx.setting_as::<u32>("furnaces").unwrap_or(0);
        if count > 0 {
            if self.ticks == FURNACE_TICK {
                let at: Vec<_> = sources(count, 2).collect();
                let _ = furnaces::place(ctx, WORLD, &at);
            }
            return;
        }
        // A chunk that is not loaded yet is left out by the host, and a failed call shows in
        // the benchmark as a flood that costs nothing.
        let period = ctx.setting_as::<u32>("period").unwrap_or(PERIOD).max(2);
        let lit = ctx.setting_as::<u32>("light").unwrap_or(0) > 0;
        let block = if lit {
            "minecraft:glowstone"
        } else {
            "minecraft:water"
        };
        let at = self.ticks % period;
        let _ = if at == 1 {
            Self::set(ctx, block)
        } else if at == (1 + period / 2) % period {
            Self::set(ctx, "minecraft:air")
        } else {
            Ok(())
        };
    }
}

//! `test:preview` hears of each map that loot makes, asks the generator for the biomes that
//! the map covers and draws them on it.
#![no_std]
extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use orewyn::events::{LootMap, Reaction};
use orewyn::prelude::*;

/// Asks for one biome for each pixel of the map.
fn ask(ctx: &mut Ctx, world: &str, map: i32) -> Result<Option<Ticket>, Error> {
    let world = ctx.world(world)?;
    let Some(info) = ctx.map_info(map)? else {
        return Ok(None);
    };
    let step = 1 << info.scale;
    let block = |middle: i32, pixel: i32| middle + (pixel - 64) * step;
    let positions: Vec<BlockPos> = (0..128)
        .flat_map(|z| (0..128).map(move |x| (x, z)))
        .map(|(x, z)| [block(info.x, x), 64, block(info.z, z)].into())
        .collect();
    ctx.fetch_biomes(world, &positions).map(Some)
}

#[orewyn::plugin(id = "test:preview")]
#[derive(Default)]
struct Preview {
    /// The maps that wait for their biomes.
    waiting: BTreeMap<Ticket, i32>,
}

#[orewyn::handlers(id = "test:preview")]
impl Preview {
    #[orewyn::react("orewyn:loot/map")]
    fn made(&mut self, ctx: &mut Ctx, r: &Reaction<LootMap>) -> Result<(), Error> {
        if let Some(ticket) = ask(ctx, r.world, r.event.map)? {
            self.waiting.insert(ticket, r.event.map);
        }
        Ok(())
    }

    #[orewyn::fetched_biomes]
    fn sampled(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<u32>>) -> Result<(), Error> {
        let Some(map) = self.waiting.remove(&reply.ticket) else {
            return Ok(());
        };
        // The map colour of a biome: the colour of the same number, in its usual shade.
        let color = |id: &u32| u8::try_from(id * 4 + 2).unwrap_or_default();
        let colors: Vec<u8> = reply.result.clone()?.iter().map(color).collect();
        ctx.set_map_pixels_for_all(map, 0, 0, 128, &colors)
    }
}

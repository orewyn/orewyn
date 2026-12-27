//! `end_platform`: the obsidian square that a traveller arrives on, with the air above it.

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::registry::State;

/// `end_platform`, with the states it places.
pub struct EndPlatform {
    obsidian: State,
    air: State,
}

impl EndPlatform {
    pub(super) fn parse(lib: &Library) -> Result<Self, DataError> {
        let block = |name: &str| {
            lib.shared
                .registry
                .default_state(name)
                .ok_or_else(|| bad(name))
        };
        Ok(Self {
            obsidian: block("minecraft:obsidian")?,
            air: block("minecraft:air")?,
        })
    }

    /// `createEndPlatform(level, origin, false)`: writes only where the block differs.
    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let [ox, oy, oz] = origin;
        for dz in -2..=2 {
            for dx in -2..=2 {
                for dy in -1..3 {
                    let state = if dy == -1 { self.obsidian } else { self.air };
                    let (x, y, z) = (ox + dx, oy + dy, oz + dz);
                    let reg = &ctx.region.shared.registry;
                    if reg.block_index(ctx.region.get(x, y, z)) != reg.block_index(state) {
                        ctx.region.set(x, y, z, state);
                    }
                }
            }
        }
        true
    }
}

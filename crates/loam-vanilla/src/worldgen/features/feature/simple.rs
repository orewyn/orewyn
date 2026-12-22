//! `simple_block`.

use serde_json::Value;

use super::Ctx;
use crate::worldgen::data::DataError;
use crate::worldgen::features::library::Library;
use crate::worldgen::features::region::Region;
use crate::worldgen::features::registry::{State, flag};
use crate::worldgen::features::state_provider::StateProvider;
use crate::worldgen::features::survive::can_survive;

/// The bits that make up a fluid state.
const FLUID_BITS: u64 = flag::FLUID
    | flag::LAVA
    | flag::FLUID_SOURCE
    | flag::FLUID_FALLING
    | (15 << flag::AMOUNT_SHIFT);

/// The config of `simple_block`.
pub struct SimpleBlock {
    to_place: StateProvider,
}

/// `DoublePlantBlock.copyWaterloggedFrom`.
fn copy_waterlogged(region: &Region, pos: [i32; 3], state: State) -> State {
    let reg = &region.shared.registry;
    if !reg.has_property(state, "waterlogged") {
        return state;
    }
    let here = region.get(pos[0], pos[1], pos[2]);
    let water = reg.has(here, flag::FLUID) && !reg.has(here, flag::LAVA);
    reg.with(state, "waterlogged", if water { "true" } else { "false" })
}

/// `DoublePlantBlock.placeAt`.
pub fn place_double_plant(region: &mut Region, state: State, pos: [i32; 3]) {
    let upper = [pos[0], pos[1] + 1, pos[2]];
    let lower_state = region.shared.registry.with(state, "half", "lower");
    let upper_state = region.shared.registry.with(state, "half", "upper");
    let lower_state = copy_waterlogged(region, pos, lower_state);
    region.set(pos[0], pos[1], pos[2], lower_state);
    let upper_state = copy_waterlogged(region, upper, upper_state);
    region.set(upper[0], upper[1], upper[2], upper_state);
}

impl SimpleBlock {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            to_place: StateProvider::parse(lib, &v["to_place"])?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let Some(state) = self.to_place.get_optional(ctx.region, ctx.random, origin) else {
            return false;
        };
        if !can_survive(ctx.region, state, origin) {
            return false;
        }
        let reg = &ctx.region.shared.registry;
        if reg.is_class(state, "DoublePlantBlock") {
            let above = ctx.region.get(origin[0], origin[1] + 1, origin[2]);
            if !reg.has(above, flag::AIR) {
                let same_fluid = reg.flags(state) & FLUID_BITS == reg.flags(above) & FLUID_BITS;
                if !same_fluid || !reg.has(above, flag::REPLACEABLE) {
                    return false;
                }
            }
            place_double_plant(ctx.region, state, origin);
        } else if reg.is_class(state, "MossyCarpetBlock") {
            // ponytail: placed as a plain block. Upgrade path: port `MossyCarpetBlock.placeAt`.
            ctx.region.set(origin[0], origin[1], origin[2], state);
        } else {
            ctx.region.set(origin[0], origin[1], origin[2], state);
        }
        true
    }
}

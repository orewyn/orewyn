//! The survival rules that look at more than the class of the block below.

use super::{Level, center_sturdy, is_tag, may_place_on, sturdy};
use crate::vanilla::worldgen::features::pos::below;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::registry::{State, flag};

/// The blocks whose rule asks only about the block below; `None` for other blocks.
pub(super) fn on_support(region: &dyn Level, state: State, support: State) -> Option<bool> {
    let reg = region.states();
    if reg.is_class(state, "FireBlock") {
        // ponytail: vanilla also lets fire stand beside a flammable block, and no feature places
        // fire there. Upgrade path: the burn odds in the block report.
        return Some(sturdy(region, support, Dir::Up));
    }
    if reg.is_class(state, "SoulFireBlock") {
        return Some(is_tag(region, "soul_fire_base_blocks", support));
    }
    if reg.is_class(state, "MushroomBlock") {
        return Some(center_sturdy(region, support, Dir::Up));
    }
    if reg.is_class(state, "LeafLitterBlock") {
        return Some(sturdy(region, support, Dir::Up));
    }
    if reg.is_class(state, "CactusFlowerBlock") {
        let survives = is_tag(region, "support_override_cactus_flower", support)
            || center_sturdy(region, support, Dir::Up);
        return Some(survives);
    }
    if reg.is_class(state, "SnowLayerBlock") {
        return Some(snow_layer(region, state, support));
    }
    None
}

/// Tall seagrass also needs the full water of a source around it.
pub(super) fn tall_seagrass(
    region: &dyn Level,
    state: State,
    pos: [i32; 3],
    support: State,
) -> bool {
    let reg = region.states();
    let here = region.at(pos);
    let water_full = reg.has(here, flag::FLUID)
        && !reg.has(here, flag::LAVA)
        && (reg.flags(here) >> flag::AMOUNT_SHIFT) & 15 == 8;
    may_place_on(region, state, support, below(pos)) && water_full
}

pub(super) fn sugar_cane(region: &dyn Level, state: State, support: State, b: [i32; 3]) -> bool {
    let reg = region.states();
    if reg.block_index(support) == reg.block_index(state) {
        return true;
    }
    if !is_tag(region, "supports_sugar_cane", support) {
        return false;
    }
    Dir::HORIZONTAL.iter().any(|d| {
        let p = d.from(b);
        let neighbour = region.at(p);
        let fluid = if reg.has(neighbour, flag::LAVA) {
            "minecraft:lava"
        } else {
            "minecraft:water"
        };
        let fluid_ok = reg.has(neighbour, flag::FLUID)
            && region
                .fluid_tags()
                .contains("supports_sugar_cane_adjacently", fluid);
        fluid_ok || is_tag(region, "supports_sugar_cane_adjacently", neighbour)
    })
}

pub(super) fn cactus(region: &dyn Level, state: State, pos: [i32; 3], support: State) -> bool {
    let reg = region.states();
    for d in Dir::HORIZONTAL {
        let p = d.from(pos);
        let n = region.at(p);
        if reg.has(n, flag::SOLID) || (reg.has(n, flag::FLUID) && reg.has(n, flag::LAVA)) {
            return false;
        }
    }
    let above = region.at([pos[0], pos[1] + 1, pos[2]]);
    (reg.block_index(support) == reg.block_index(state)
        || is_tag(region, "supports_cactus", support))
        && !reg.has(above, flag::LIQUID)
}

fn snow_layer(region: &dyn Level, state: State, support: State) -> bool {
    let reg = region.states();
    if is_tag(region, "cannot_support_snow_layer", support) {
        return false;
    }
    if is_tag(region, "support_override_snow_layer", support) {
        return true;
    }
    // `Block.isFaceFull(collisionShape, UP)`: a full collision block is the shapes' closest match.
    reg.has(support, flag::FULL_COLLISION)
        || (reg.block_index(support) == reg.block_index(state)
            && reg.get(support, "layers") == Some("8"))
}

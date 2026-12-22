//! `BlockState.canSurvive`: the survival rules of plants and other blocks that features place.
//!
//! The rules follow the Java class of each block (`block_classes.json`). A class without a rule
//! survives anywhere, as vanilla's default does.

use super::predicate::Dir;
use super::region::Region;
use super::registry::{State, flag};

fn below(p: [i32; 3]) -> [i32; 3] {
    [p[0], p[1] - 1, p[2]]
}

fn sturdy(region: &Region, state: State, dir: Dir) -> bool {
    let at = Dir::ALL.iter().position(|d| *d == dir).unwrap_or(0) as u32;
    region
        .shared
        .registry
        .has(state, 1 << (flag::STURDY_SHIFT + at))
}

fn center_sturdy(region: &Region, state: State, dir: Dir) -> bool {
    let at = Dir::ALL.iter().position(|d| *d == dir).unwrap_or(0) as u32;
    region
        .shared
        .registry
        .has(state, 1 << (flag::CENTER_SHIFT + at))
}

fn is_tag(region: &Region, tag: &str, state: State) -> bool {
    region
        .shared
        .blocks
        .contains(tag, region.shared.registry.name(state))
}

fn water_source(region: &Region, state: State) -> bool {
    let reg = &region.shared.registry;
    reg.has(state, flag::FLUID) && !reg.has(state, flag::LAVA) && reg.has(state, flag::FLUID_SOURCE)
}

/// `mayPlaceOn(belowState, level, belowPos)` of the block's class.
fn may_place_on(region: &Region, block: State, support: State, support_pos: [i32; 3]) -> bool {
    let reg = &region.shared.registry;
    let tag = |t: &str| is_tag(region, t, support);
    if reg.is_class(block, "SeagrassBlock") || reg.is_class(block, "TallSeagrassBlock") {
        return sturdy(region, support, Dir::Up) && !tag("cannot_support_seagrass");
    }
    if reg.is_class(block, "DryVegetationBlock") {
        return tag("supports_dry_vegetation");
    }
    if reg.is_class(block, "LilyPadBlock") {
        let here = region.get(support_pos[0], support_pos[1], support_pos[2]);
        let above = region.get(support_pos[0], support_pos[1] + 1, support_pos[2]);
        let fluid_ok = reg.has(here, flag::FLUID)
            && reg.has(here, flag::FLUID_SOURCE)
            && region.shared.fluids.contains(
                "supports_lily_pad",
                if reg.has(here, flag::LAVA) {
                    "minecraft:lava"
                } else {
                    "minecraft:water"
                },
            );
        return (fluid_ok || tag("supports_lily_pad")) && !reg.has(above, flag::FLUID);
    }
    if reg.is_class(block, "SmallDripleafBlock") {
        let above = region.get(support_pos[0], support_pos[1] + 1, support_pos[2]);
        return tag("supports_small_dripleaf")
            || (water_source(region, above) && tag("supports_vegetation"));
    }
    if [
        "NetherRootsBlock",
        "NetherFungusBlock",
        "NetherSproutsBlock",
    ]
    .iter()
    .any(|class| reg.is_class(block, class))
    {
        // Each has its own tag, named after the block.
        let name = reg.name(block).trim_start_matches("minecraft:");
        return tag(&format!("supports_{name}"));
    }
    if reg.is_class(block, "VegetationBlock") {
        return tag("supports_vegetation");
    }
    true
}

/// `state.canSurvive(level, pos)`.
#[must_use]
pub fn can_survive(region: &Region, state: State, pos: [i32; 3]) -> bool {
    let reg = &region.shared.registry;
    let get = |p: [i32; 3]| region.get(p[0], p[1], p[2]);
    let b = below(pos);
    let support = get(b);
    if reg.is_class(state, "DoublePlantBlock") && reg.get(state, "half") == Some("upper") {
        return reg.block_index(support) == reg.block_index(state)
            && reg.get(support, "half") == Some("lower");
    }
    if reg.is_class(state, "TallSeagrassBlock") {
        let here = get(pos);
        let water_full = reg.has(here, flag::FLUID)
            && !reg.has(here, flag::LAVA)
            && (reg.flags(here) >> flag::AMOUNT_SHIFT) & 15 == 8;
        return may_place_on(region, state, support, b) && water_full;
    }
    if reg.is_class(state, "SmallDripleafBlock") || reg.is_class(state, "BigDripleafBlock") {
        return may_place_on(region, state, support, b);
    }
    if reg.is_class(state, "SugarCaneBlock") {
        return sugar_cane(region, state, support, b);
    }
    if reg.is_class(state, "CactusBlock") {
        return cactus(region, state, pos, support);
    }
    if reg.is_class(state, "FireBlock") {
        // ponytail: vanilla also lets fire stand beside a flammable block, and no feature places
        // fire there. Upgrade path: the burn odds of `FireBlock` in `BlockReport.java`.
        return sturdy(region, support, Dir::Up);
    }
    if reg.is_class(state, "SoulFireBlock") {
        return is_tag(region, "soul_fire_base_blocks", support);
    }
    if reg.is_class(state, "MushroomBlock") {
        return center_sturdy(region, support, Dir::Up);
    }
    if reg.is_class(state, "SnowLayerBlock") {
        return snow_layer(region, state, support);
    }
    if reg.is_class(state, "CarpetBlock") {
        return !reg.has(support, flag::AIR);
    }
    if reg.is_class(state, "VegetationBlock") {
        return may_place_on(region, state, support, b);
    }
    true
}

fn sugar_cane(region: &Region, state: State, support: State, b: [i32; 3]) -> bool {
    let reg = &region.shared.registry;
    if reg.block_index(support) == reg.block_index(state) {
        return true;
    }
    if !is_tag(region, "supports_sugar_cane", support) {
        return false;
    }
    Dir::HORIZONTAL.iter().any(|d| {
        let p = d.from(b);
        let neighbour = region.get(p[0], p[1], p[2]);
        let fluid = if reg.has(neighbour, flag::LAVA) {
            "minecraft:lava"
        } else {
            "minecraft:water"
        };
        let fluid_ok = reg.has(neighbour, flag::FLUID)
            && region
                .shared
                .fluids
                .contains("supports_sugar_cane_adjacently", fluid);
        fluid_ok || is_tag(region, "supports_sugar_cane_adjacently", neighbour)
    })
}

fn cactus(region: &Region, state: State, pos: [i32; 3], support: State) -> bool {
    let reg = &region.shared.registry;
    for d in Dir::HORIZONTAL {
        let p = d.from(pos);
        let n = region.get(p[0], p[1], p[2]);
        if reg.has(n, flag::SOLID) || (reg.has(n, flag::FLUID) && reg.has(n, flag::LAVA)) {
            return false;
        }
    }
    let above = region.get(pos[0], pos[1] + 1, pos[2]);
    (reg.block_index(support) == reg.block_index(state)
        || is_tag(region, "supports_cactus", support))
        && !reg.has(above, flag::LIQUID)
}

fn snow_layer(region: &Region, state: State, support: State) -> bool {
    let reg = &region.shared.registry;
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

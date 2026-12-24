//! The `updateShape` rules that placing a template applies to its own blocks.

use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::features::survive::water_source;

/// `PotentSulfurBlock.validBlockState`, for a block that was just placed.
pub(super) fn geyser(region: &Region, [x, y, z]: [i32; 3], state: State) -> State {
    let shared = &region.shared;
    let registry = &shared.registry;
    let above = region.get(x, y + 1, z);
    let below = region.get(x, y - 1, z);
    let settled = !registry.has(below, flag::FLUID) || registry.has(below, flag::FLUID_SOURCE);
    let causes = |tag| settled && shared.blocks.contains(tag, registry.name(below));
    let kind = if !water_source(region, above) {
        "dry"
    } else if causes("minecraft:causes_continuous_geyser_eruptions") {
        "continuous"
    } else if causes("minecraft:causes_periodic_geyser_eruptions") {
        "dormant"
    } else {
        "wet"
    };
    registry.with(state, "potent_sulfur_state", kind)
}

/// `SpeleothemBlock.calculateSpeleothemThickness`: how thick a spike is between its
/// neighbours.
pub(super) fn spike(region: &Region, pos: [i32; 3], state: State) -> State {
    let registry = &region.shared.registry;
    let Some(tip) = registry
        .get(state, "vertical_direction")
        .and_then(Dir::parse)
    else {
        return state;
    };
    let at = |pos: [i32; 3]| region.get(pos[0], pos[1], pos[2]);
    let points = |state: State, dir: Dir| {
        registry.has_property(state, "thickness")
            && registry.get(state, "vertical_direction") == Some(dir.name())
    };
    let front = at(tip.from(pos));
    let thickness = if points(front, tip.opposite())
        && registry.block_index(front) == registry.block_index(state)
    {
        let merge = registry.get(state, "thickness") == Some("tip_merge")
            || registry.get(front, "thickness") == Some("tip_merge");
        if merge { "tip_merge" } else { "tip" }
    } else if !points(front, tip) {
        "tip"
    } else if !matches!(registry.get(front, "thickness"), Some("tip" | "tip_merge")) {
        if points(at(tip.opposite().from(pos)), tip) {
            "middle"
        } else {
            "base"
        }
    } else {
        "frustum"
    };
    registry.with(state, "thickness", thickness)
}

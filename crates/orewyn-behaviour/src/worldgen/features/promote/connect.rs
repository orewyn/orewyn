//! The shape updates of the blocks that structures place: fences, iron bars, torches, ladders and
//! wall banners.

use super::{Dir, Region, State, removed};
use crate::vanilla::worldgen::features::registry::flag;
use crate::vanilla::worldgen::math::java;

/// The new state of a fence, a pane, a torch, a ladder or a wall banner; `None` for other
/// blocks.
pub(super) fn update(region: &Region, state: State, pos: [i32; 3], towards: Dir) -> Option<State> {
    let reg = &region.shared.registry;
    let fence = reg.is_class(state, "FenceBlock");
    if fence || reg.is_class(state, "IronBarsBlock") {
        return Some(side(region, state, pos, towards, fence));
    }
    if reg.is_class(state, "WallBannerBlock") {
        return wall_banner(region, state, pos, towards);
    }
    hanging(region, state, pos, towards)
}

/// A fence or a pane joins or lets go of its neighbour to the side.
fn side(region: &Region, state: State, pos: [i32; 3], towards: Dir, fence: bool) -> State {
    if !Dir::HORIZONTAL.contains(&towards) {
        return state;
    }
    let joins = if fence {
        fence_joins(region, state, pos, towards)
    } else {
        bars_join(region, pos, towards)
    };
    let joins = if joins { "true" } else { "false" };
    region.shared.registry.with(state, towards.name(), joins)
}

/// A wall banner stays while the block behind it is solid.
fn wall_banner(region: &Region, state: State, pos: [i32; 3], towards: Dir) -> Option<State> {
    let reg = &region.shared.registry;
    let holder = Dir::parse(reg.get(state, "facing")?)?.opposite();
    let at = holder.from(pos);
    let held = towards != holder || region.has(at[0], at[1], at[2], flag::SOLID);
    Some(if held { state } else { removed(region, state) })
}

/// A torch or a ladder stays while the face it hangs on holds it; `None` for other blocks.
fn hanging(region: &Region, state: State, pos: [i32; 3], towards: Dir) -> Option<State> {
    let reg = &region.shared.registry;
    // Where the block that holds it is, and the face of that block it hangs on.
    let (holder, face) =
        if reg.is_class(state, "WallTorchBlock") || reg.is_class(state, "LadderBlock") {
            let facing = Dir::parse(reg.get(state, "facing")?)?;
            (facing.opposite(), facing)
        } else if reg.is_class(state, "TorchBlock") {
            (Dir::Down, Dir::Up)
        } else {
            return None;
        };
    if towards != holder {
        return Some(state);
    }
    let at = holder.from(pos);
    let held = if holder == Dir::Down {
        region.has(at[0], at[1], at[2], 1 << (flag::CENTER_SHIFT + index(face)))
    } else {
        region.is_sturdy(at, face)
    };
    Some(if held { state } else { removed(region, state) })
}

fn index(dir: Dir) -> u32 {
    java::count(Dir::ALL.iter().position(|d| *d == dir).unwrap_or(0)).cast_unsigned()
}

/// Whether a sturdy face of `name` still joins nothing.
fn never_joins(region: &Region, state: State) -> bool {
    let reg = &region.shared.registry;
    reg.is_class(state, "LeavesBlock")
        || matches!(
            reg.name(state),
            "minecraft:barrier"
                | "minecraft:carved_pumpkin"
                | "minecraft:jack_o_lantern"
                | "minecraft:melon"
                | "minecraft:pumpkin"
        )
        || region
            .shared
            .blocks
            .contains("shulker_boxes", reg.name(state))
}

/// Whether a fence connects to the neighbour.
fn fence_joins(region: &Region, state: State, pos: [i32; 3], towards: Dir) -> bool {
    let reg = &region.shared.registry;
    let tags = &region.shared.blocks;
    let at = towards.from(pos);
    let other = region.get(at[0], at[1], at[2]);
    let name = reg.name(other);
    let wooden = |n: &str| tags.contains("wooden_fences", n);
    let same = tags.contains("fences", name) && wooden(name) == wooden(reg.name(state));
    // A gate joins the fences it closes between.
    let gate = reg.is_class(other, "FenceGateBlock")
        && reg
            .get(other, "facing")
            .and_then(Dir::parse)
            .is_some_and(|facing| facing != towards && facing != towards.opposite());
    let solid = region.is_sturdy(at, towards.opposite()) && !never_joins(region, other);
    solid || same || gate
}

/// Whether a pane or bar attaches to the neighbour.
fn bars_join(region: &Region, pos: [i32; 3], towards: Dir) -> bool {
    let reg = &region.shared.registry;
    let at = towards.from(pos);
    let other = region.get(at[0], at[1], at[2]);
    let solid = region.is_sturdy(at, towards.opposite()) && !never_joins(region, other);
    solid
        || reg.is_class(other, "IronBarsBlock")
        || region.shared.blocks.contains("walls", reg.name(other))
}

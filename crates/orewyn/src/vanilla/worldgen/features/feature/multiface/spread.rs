//! `MultifaceSpreader`: the block's states and one spread step.

use super::Multiface;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::shuffle;
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::features::survive::water_source;

/// Whether the two directions lie on one axis.
fn same_axis(a: Dir, b: Dir) -> bool {
    a == b || a == b.opposite()
}

/// `MultifaceBlock.hasFace`.
pub(in crate::vanilla::worldgen::features::feature) fn has_face(
    region: &Region,
    state: State,
    face: Dir,
) -> bool {
    region.shared.registry.get(state, face.name()) == Some("true")
}

/// `MultifaceBlock.getStateForPlacement`: `block` with the face added at `pos`, or nothing
/// where the face is taken or cannot attach.
pub(in crate::vanilla::worldgen::features::feature) fn placement_state(
    region: &Region,
    block: State,
    pos: [i32; 3],
    face: Dir,
) -> Option<State> {
    let old = region.get(pos[0], pos[1], pos[2]);
    let registry = &region.shared.registry;
    let same = registry.block_index(old) == registry.block_index(block);
    if (same && has_face(region, old, face)) || !region.can_attach(pos, face) {
        return None;
    }
    let base = if same {
        old
    } else if water_source(region, old) {
        registry.with(block, "waterlogged", "true")
    } else {
        block
    };
    Some(registry.with(base, face.name(), "true"))
}

impl Multiface {
    /// `getStateForPlacement`: the block with the face added, or nothing where it cannot attach.
    pub(super) fn state_for(&self, ctx: &Ctx, pos: [i32; 3], face: Dir) -> Option<State> {
        placement_state(ctx.region, self.block, pos, face)
    }

    fn can_spread_into(&self, ctx: &Ctx, pos: [i32; 3], face: Dir) -> bool {
        let old = ctx.region.get(pos[0], pos[1], pos[2]);
        let registry = &ctx.region.shared.registry;
        let replaceable = registry.has(old, flag::AIR)
            || registry.block_index(old) == registry.block_index(self.block)
            || (registry.name(old) == "minecraft:water" && registry.has(old, flag::FLUID_SOURCE));
        replaceable && self.state_for(ctx, pos, face).is_some()
    }

    /// `spreadFromFaceTowardRandomDirection`: the first direction that takes a new face.
    pub(super) fn spread(&self, ctx: &mut Ctx, state: State, pos: [i32; 3], face: Dir) {
        let mut directions = Dir::ALL;
        shuffle(&mut directions, ctx.random);
        for towards in directions {
            if same_axis(towards, face)
                || !has_face(ctx.region, state, face)
                || has_face(ctx.region, state, towards)
            {
                continue;
            }
            // Same position, same plane, around the corner.
            let beside = towards.from(pos);
            let choices = [
                (pos, towards),
                (beside, face),
                (face.from(beside), towards.opposite()),
            ];
            let Some(&(at, on)) = choices
                .iter()
                .find(|&&(at, on)| self.can_spread_into(ctx, at, on))
            else {
                continue;
            };
            if let Some(new) = self.state_for(ctx, at, on) {
                ctx.region.mark(at[0], at[1], at[2]);
                if ctx.region.set(at[0], at[1], at[2], new) {
                    return;
                }
            }
        }
    }
}
